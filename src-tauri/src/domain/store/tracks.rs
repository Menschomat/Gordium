use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::super::audio::{
    is_id3_standard_format, write_artwork_to_file, write_genre_tags_to_file, write_metadata_to_file,
};
use super::super::metadata::{build_source_link, suggest_metadata_from_filename};
use super::super::model::{
    MAX_PINNED_GENRES, ParsedMetadataSuggestion, PlaybackReport, PlaybackReportStatus,
    SourceLinkKind, TrackAvailability, TrackMetadataUpdate, WorkspaceSnapshot,
};
use super::super::progress::ProgressReporter;
use super::super::soundcloud::SoundCloudTrackSync;
use super::super::{convert, musicbrainz, players};
use super::LibraryStore;

impl LibraryStore {
    pub fn assign_track_genre(
        &self,
        track_id: &str,
        genre_id: &str,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let genre_name = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == genre_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "Selected genre does not exist.".to_owned())?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;
        if !is_id3_standard_format(&track.format) {
            return Err(format!(
                "{} does not support standard ID3 tags. Convert this file to AIFF first.",
                track.format
            ));
        }
        let path = Path::new(&track.canonical_path);
        if track.availability == TrackAvailability::Available && path.exists() {
            write_genre_tags_to_file(path, std::slice::from_ref(&genre_name))?;
            track.original_genres = vec![genre_name.clone()];
            track.source_tags_changed = false;
        }
        let track_name = track
            .title
            .clone()
            .unwrap_or_else(|| track.filename.clone());
        track.approved_genre_id = Some(genre_id.to_owned());
        track.swipe_deferred = false;

        Self::commit(
            &mut inner,
            Some(format!("Assign \"{track_name}\" to \"{genre_name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn defer_track(&self, track_id: &str) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;
        let track_name = track
            .title
            .clone()
            .unwrap_or_else(|| track.filename.clone());
        if track.swipe_deferred {
            // Idempotent: deferring again never duplicates or pushes redundant undo noise.
            return Ok(Self::build_snapshot(&inner));
        }
        track.swipe_deferred = true;

        Self::commit(
            &mut inner,
            Some(format!("Defer \"{track_name}\" to Later")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    /// Moves a single registered track's source file to the OS Trash and removes it from Gordium.
    /// Does not push to the in-memory undo stack because OS Trash recovery happens in the OS.
    pub fn trash_track(&self, track_id: &str) -> Result<(String, WorkspaceSnapshot), String> {
        let (canonical_path, display_name) = {
            let inner = self.lock()?;
            let track = inner
                .state
                .tracks
                .iter()
                .find(|t| t.id == track_id)
                .ok_or_else(|| "Track not found.".to_owned())?;
            (
                PathBuf::from(&track.canonical_path),
                track
                    .title
                    .clone()
                    .unwrap_or_else(|| track.filename.clone()),
            )
        };

        if !canonical_path.exists() {
            return Err(
                "Audio file is missing or offline and cannot be moved to Trash.".to_owned(),
            );
        }

        trash::delete(&canonical_path).map_err(|e| format!("Failed to move file to Trash: {e}"))?;

        let mut inner = self.lock()?;
        let before = inner.state.clone();
        inner.state.tracks.retain(|t| t.id != track_id);
        Self::commit(&mut inner, None, Vec::new(), before)?;
        Self::refresh_duplicates(&mut inner);

        // Drop any cached waveform entries for the removed track.
        let prefix = format!("{track_id}:");
        if let Ok(mut cache) = self.waveform_cache.lock() {
            cache.retain(|k, _| !k.starts_with(&prefix));
        }

        Ok((display_name, Self::build_snapshot(&inner)))
    }

    pub fn preview_convert_tracks(
        &self,
        track_ids: &[String],
        target_format: convert::ConversionTargetFormat,
        for_player_id: Option<&str>,
    ) -> Result<convert::ConversionPreview, String> {
        let inner = self.lock()?;
        Ok(convert::build_conversion_preview(
            track_ids,
            target_format,
            for_player_id,
            &inner.state.tracks,
        ))
    }

    #[cfg(test)]
    pub fn convert_tracks_in_place(
        &self,
        track_ids: &[String],
        target_format: convert::ConversionTargetFormat,
        for_player_id: Option<&str>,
        cancel_flag: &std::sync::atomic::AtomicBool,
    ) -> Result<(convert::ConversionReport, WorkspaceSnapshot), String> {
        self.convert_tracks_in_place_with_progress(
            track_ids,
            target_format,
            for_player_id,
            cancel_flag,
            &ProgressReporter::noop(),
        )
    }

    pub fn convert_tracks_in_place_with_progress(
        &self,
        track_ids: &[String],
        target_format: convert::ConversionTargetFormat,
        for_player_id: Option<&str>,
        cancel_flag: &std::sync::atomic::AtomicBool,
        progress: &ProgressReporter,
    ) -> Result<(convert::ConversionReport, WorkspaceSnapshot), String> {
        let tracks = {
            let inner = self.lock()?;
            inner.state.tracks.clone()
        };

        let (report, updates) = convert::execute_in_place_conversion_with_progress(
            track_ids,
            target_format,
            for_player_id,
            &tracks,
            cancel_flag,
            progress,
        );

        let mut inner = self.lock()?;
        if !updates.is_empty() {
            let before = inner.state.clone();
            let mut evicted_ids = Vec::with_capacity(updates.len());
            for upd in updates {
                if let Some(track) = inner.state.tracks.iter_mut().find(|t| t.id == upd.track_id) {
                    track.canonical_path = upd.new_canonical_path;
                    track.filename = upd.new_filename;
                    track.format = upd.new_format;
                    track.detected_container = upd.detected_container;
                    track.extension_mismatch = upd.extension_mismatch;
                    track.codec = upd.codec;
                    track.sample_rate_hz = upd.sample_rate_hz;
                    track.bit_depth = upd.bit_depth;
                    track.bitrate_kbps = upd.bitrate_kbps;
                    track.bitrate_kind = upd.bitrate_kind;
                    track.channels = upd.channels;
                    track.original_genres = upd.preserved_genres;
                    track.source_tags_changed = false;
                    track.duration_secs = upd.duration_secs;
                    track.file_size = upd.file_size;
                    track.modified_ms = upd.modified_ms;
                    track.availability = TrackAvailability::Available;
                    evicted_ids.push(upd.track_id);
                }
            }
            Self::commit(&mut inner, None, Vec::new(), before)?;
            Self::refresh_duplicates(&mut inner);

            if let Ok(mut cache) = self.waveform_cache.lock() {
                for id in evicted_ids {
                    let prefix = format!("{id}:");
                    cache.retain(|k, _| !k.starts_with(&prefix));
                }
            }
        }

        Ok((report, Self::build_snapshot(&inner)))
    }

    pub fn suggest_track_metadata(
        &self,
        track_id: &str,
    ) -> Result<ParsedMetadataSuggestion, String> {
        let inner = self.lock()?;
        let track = inner
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;
        Ok(suggest_metadata_from_filename(
            &track.filename,
            track.artist.as_deref(),
            track.title.as_deref(),
        ))
    }

    /// Updates selected metadata fields on a track. Never blanks an existing value with `None`.
    /// For unlocked standard formats, also writes title/artist/album/year directly in place.
    pub fn update_track_metadata(
        &self,
        track_id: &str,
        update: TrackMetadataUpdate,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;

        let clean_opt = |opt: Option<String>| -> Option<String> {
            opt.map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|s| !s.is_empty())
        };

        let next_title = clean_opt(update.title);
        let next_artist = clean_opt(update.artist);
        let next_mix = clean_opt(update.mix);
        let next_album = clean_opt(update.release_album);
        let next_label = clean_opt(update.label);
        let next_key = clean_opt(update.musical_key);
        let next_year = update.year.filter(|&y| (1900..=2100).contains(&y));
        let next_bpm = update
            .bpm
            .filter(|&b| b.is_finite() && (20.0..=400.0).contains(&b));

        if let Some(ref v) = next_title {
            track.title = Some(v.clone());
        }
        if let Some(ref v) = next_artist {
            track.artist = Some(v.clone());
        }
        if let Some(ref v) = next_mix {
            track.mix = Some(v.clone());
        }
        if let Some(ref v) = next_album {
            track.release_album = Some(v.clone());
        }
        if let Some(ref v) = next_label {
            track.label = Some(v.clone());
        }
        if let Some(y) = next_year {
            track.year = Some(y);
        }
        if let Some(b) = next_bpm {
            track.bpm = Some(b);
        }
        if let Some(ref v) = next_key {
            track.musical_key = Some(v.clone());
        }

        if is_id3_standard_format(&track.format)
            && track.availability == TrackAvailability::Available
        {
            let p = Path::new(&track.canonical_path);
            if p.exists() {
                let effective_title = match (track.title.as_deref(), track.mix.as_deref()) {
                    (Some(t), Some(m))
                        if !t.to_ascii_lowercase().contains(&m.to_ascii_lowercase()) =>
                    {
                        Some(format!("{t} ({m})"))
                    }
                    (Some(t), _) => Some(t.to_owned()),
                    _ => None,
                };
                if let Err(err) = write_metadata_to_file(
                    p,
                    effective_title.as_deref(),
                    track.artist.as_deref(),
                    track.release_album.as_deref(),
                    track.year,
                ) {
                    inner.state = before;
                    return Err(err);
                }
            }
        }

        let track_name = track
            .title
            .clone()
            .unwrap_or_else(|| track.filename.clone());
        Self::commit(
            &mut inner,
            Some(format!("Update metadata for \"{track_name}\"")),
            Vec::new(),
            before,
        )?;
        Self::refresh_duplicates(&mut inner);
        Ok(Self::build_snapshot(&inner))
    }

    /// Applies SoundCloud oEmbed metadata, artwork, and source link to a track.
    pub fn apply_soundcloud_sync(
        &self,
        track_id: &str,
        sync: SoundCloudTrackSync,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;

        if !sync.title.trim().is_empty() {
            track.title = Some(sync.title.trim().to_owned());
        }
        if !sync.artist.trim().is_empty() {
            track.artist = Some(sync.artist.trim().to_owned());
        }

        let already_linked = track
            .source_links
            .iter()
            .any(|l| l.url.eq_ignore_ascii_case(&sync.canonical_url));
        if !already_linked
            && let Ok(link) = build_source_link(
                "SoundCloud",
                &sync.canonical_url,
                SourceLinkKind::ExactRecording,
                Some("Synced from SoundCloud".to_owned()),
            )
        {
            track.source_links.push(link);
        }

        if is_id3_standard_format(&track.format)
            && track.availability == TrackAvailability::Available
        {
            let p = Path::new(&track.canonical_path);
            if p.exists() {
                if let Err(err) = write_metadata_to_file(
                    p,
                    track.title.as_deref(),
                    track.artist.as_deref(),
                    None,
                    None,
                ) {
                    inner.state = before;
                    return Err(err);
                }
                if let (Some(bytes), Some(mime)) =
                    (sync.artwork_bytes.as_deref(), sync.artwork_mime.as_deref())
                {
                    if let Err(err) = write_artwork_to_file(p, bytes, mime) {
                        inner.state = before;
                        return Err(err);
                    }
                    track.has_artwork = true;
                    track.modified_ms = std::fs::metadata(p)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_millis() as u64);
                }
            }
        }

        let track_name = track
            .title
            .clone()
            .unwrap_or_else(|| track.filename.clone());
        Self::commit(
            &mut inner,
            Some(format!("Sync \"{track_name}\" from SoundCloud")),
            Vec::new(),
            before,
        )?;
        Self::refresh_duplicates(&mut inner);
        Ok(Self::build_snapshot(&inner))
    }

    pub fn add_track_source_link(
        &self,
        track_id: &str,
        provider: &str,
        url: &str,
        kind: SourceLinkKind,
        label: Option<String>,
    ) -> Result<WorkspaceSnapshot, String> {
        let link = build_source_link(provider, url, kind, label)?;
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;
        let track_name = track
            .title
            .clone()
            .unwrap_or_else(|| track.filename.clone());
        track.source_links.push(link);
        Self::commit(
            &mut inner,
            Some(format!("Add source link to \"{track_name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn remove_track_source_link(
        &self,
        track_id: &str,
        link_id: &str,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;
        let track_name = track
            .title
            .clone()
            .unwrap_or_else(|| track.filename.clone());
        let len_before = track.source_links.len();
        track.source_links.retain(|l| l.id != link_id);
        if track.source_links.len() == len_before {
            return Err("Source link not found.".to_owned());
        }
        Self::commit(
            &mut inner,
            Some(format!("Remove source link from \"{track_name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn evaluate_player_compatibility(
        &self,
        player_id: &str,
    ) -> Result<Vec<players::TrackCompatibilityReport>, String> {
        let profile = players::built_in_profiles()
            .into_iter()
            .find(|p| p.id == player_id)
            .ok_or_else(|| format!("Unknown player profile: {player_id}"))?;
        let inner = self.lock()?;
        let mut reports = Vec::with_capacity(inner.state.tracks.len());
        for track in &inner.state.tracks {
            reports.push(players::evaluate_track_with_profile(track, &profile)?);
        }
        Ok(reports)
    }

    pub fn record_playback_report(
        &self,
        track_id: &str,
        player_id: &str,
        status: PlaybackReportStatus,
        firmware: Option<String>,
        date: &str,
        notes: Option<String>,
    ) -> Result<WorkspaceSnapshot, String> {
        let valid_player = players::built_in_profiles()
            .into_iter()
            .any(|p| p.id == player_id);
        if !valid_player {
            return Err(format!("Unknown player profile: {player_id}"));
        }
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;

        let clean_opt = |opt: Option<String>| -> Option<String> {
            opt.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
        };
        let report = PlaybackReport {
            player_id: player_id.to_owned(),
            status,
            firmware: clean_opt(firmware),
            date: date.trim().to_owned(),
            notes: clean_opt(notes),
            file_size: track.file_size,
            modified_ms: track.modified_ms,
        };
        if let Some(existing) = track
            .playback_reports
            .iter_mut()
            .find(|r| r.player_id == player_id)
        {
            *existing = report;
        } else {
            track.playback_reports.push(report);
        }
        let track_name = track
            .title
            .clone()
            .unwrap_or_else(|| track.filename.clone());
        Self::commit(
            &mut inner,
            Some(format!(
                "Update {player_id} test report for \"{track_name}\""
            )),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    #[cfg(test)]
    pub fn batch_apply_musicbrainz(
        &self,
        entries: Vec<musicbrainz::BatchApplyCandidate>,
    ) -> Result<WorkspaceSnapshot, String> {
        self.batch_apply_musicbrainz_with_progress(entries, &ProgressReporter::noop())
    }

    pub fn batch_apply_musicbrainz_with_progress(
        &self,
        entries: Vec<musicbrainz::BatchApplyCandidate>,
        progress: &ProgressReporter,
    ) -> Result<WorkspaceSnapshot, String> {
        if entries.is_empty() {
            return Err("No candidates selected to apply.".to_owned());
        }
        let total = entries.len();
        progress.start(Some(total), Some("Applying MusicBrainz tags…".to_owned()));
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let mut applied_count = 0usize;

        for (idx, entry) in entries.into_iter().enumerate() {
            let Some(track) = inner
                .state
                .tracks
                .iter_mut()
                .find(|t| t.id == entry.track_id)
            else {
                continue;
            };
            progress.advance(idx + 1, Some(total), Some(track.filename.clone()));

            let fill = entry.fill_blanks_only;
            let title_trim = entry.title.trim();
            let artist_trim = entry.artist.trim();
            if (!fill || track.title.as_deref().unwrap_or("").is_empty()) && !title_trim.is_empty()
            {
                track.title = Some(title_trim.to_owned());
            }
            if (!fill || track.artist.as_deref().unwrap_or("").is_empty())
                && !artist_trim.is_empty()
            {
                track.artist = Some(artist_trim.to_owned());
            }
            if let Some(ref album) = entry.release_album {
                let alb = album.trim();
                if (!fill || track.release_album.as_deref().unwrap_or("").is_empty())
                    && !alb.is_empty()
                {
                    track.release_album = Some(alb.to_owned());
                }
            }
            if let Some(y) = entry.year.filter(|&v| (1900..=2100).contains(&v))
                && (!fill || track.year.is_none())
            {
                track.year = Some(y);
            }

            // Attach MusicBrainz exact_recording link if not already present.
            if let Ok(link) = build_source_link(
                "MusicBrainz",
                &entry.url,
                SourceLinkKind::ExactRecording,
                Some(format!("MBID {}", entry.mbid)),
            ) && !track.source_links.iter().any(|l| l.url == link.url)
            {
                track.source_links.push(link);
            }

            // Write approved fields directly in place for unlocked standard formats only.
            if is_id3_standard_format(&track.format)
                && track.availability == TrackAvailability::Available
            {
                let p = Path::new(&track.canonical_path);
                if p.exists() {
                    let _ = write_metadata_to_file(
                        p,
                        track.title.as_deref(),
                        track.artist.as_deref(),
                        track.release_album.as_deref(),
                        track.year,
                    );
                }
            }
            applied_count += 1;
        }

        progress.advance(total, Some(total), Some("Saving library…".to_owned()));
        Self::commit(
            &mut inner,
            Some(format!(
                "Apply MusicBrainz match to {applied_count} track(s)"
            )),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn set_pinned_genres(&self, genre_ids: Vec<String>) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let valid_ids: HashSet<&str> = inner.state.genres.iter().map(|g| g.id.as_str()).collect();
        let mut deduped = Vec::new();
        for id in genre_ids {
            if valid_ids.contains(id.as_str()) && !deduped.contains(&id) {
                deduped.push(id);
            }
            if deduped.len() >= MAX_PINNED_GENRES {
                break;
            }
        }
        let before = inner.state.clone();
        inner.state.pinned_genre_ids = deduped;
        Self::commit(
            &mut inner,
            Some("Update pinned genres".to_owned()),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }
}
