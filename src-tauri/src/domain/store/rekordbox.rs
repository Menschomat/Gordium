use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::super::audio::{
    is_id3_standard_format, write_dj_tags_to_file, write_genre_tags_to_file, write_metadata_to_file,
};
use super::super::model::{RekordboxSettings, TrackAvailability, WorkspaceSnapshot};
use super::super::progress::ProgressReporter;
use super::super::rekordbox::{
    RekordboxExportReport, RekordboxPullEntry, RekordboxPullReport, RekordboxScanReport,
    build_missing_stem_index, compute_rekordbox_diff, export_rekordbox_xml, match_rekordbox_track,
    parse_rekordbox_xml,
};
use super::LibraryStore;

impl LibraryStore {
    pub fn update_rekordbox_settings(
        &self,
        mut settings: RekordboxSettings,
    ) -> Result<WorkspaceSnapshot, String> {
        settings.xml_path = settings
            .xml_path
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        settings.export_xml_path = settings
            .export_xml_path
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());

        let mut inner = self.lock()?;
        let before = inner.state.clone();
        inner.state.rekordbox = settings;
        Self::commit(&mut inner, None, Vec::new(), before)?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn scan_rekordbox_with_progress(
        &self,
        progress: &ProgressReporter,
    ) -> Result<RekordboxScanReport, String> {
        let (xml_path, tracks, genres) = {
            let inner = self.lock()?;
            if !inner.state.rekordbox.enabled {
                return Err("Rekordbox connector is disabled in Settings.".to_owned());
            }
            let path = inner
                .state
                .rekordbox
                .xml_path
                .clone()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    "Configure your Rekordbox XML file path in Settings first.".to_owned()
                })?;
            (path, inner.state.tracks.clone(), inner.state.genres.clone())
        };

        let basename = Path::new(&xml_path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| xml_path.clone());
        progress.start(None, Some(basename));
        let rb_tracks = parse_rekordbox_xml(Path::new(&xml_path))?;
        Ok(compute_rekordbox_diff(
            &xml_path, &rb_tracks, &tracks, &genres,
        ))
    }

    pub fn apply_rekordbox_pull_with_progress(
        &self,
        entries: Vec<RekordboxPullEntry>,
        progress: &ProgressReporter,
    ) -> Result<(RekordboxPullReport, WorkspaceSnapshot), String> {
        if entries.is_empty() {
            let snap = self.get_snapshot()?;
            return Ok((
                RekordboxPullReport {
                    updated_count: 0,
                    skipped_locked_count: 0,
                    failed: Vec::new(),
                },
                snap,
            ));
        }

        let xml_path = {
            let inner = self.lock()?;
            if !inner.state.rekordbox.enabled {
                return Err("Rekordbox connector is disabled in Settings.".to_owned());
            }
            inner
                .state
                .rekordbox
                .xml_path
                .clone()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    "Configure your Rekordbox XML file path in Settings first.".to_owned()
                })?
        };

        let total = entries.len();
        progress.start(Some(total), Some("Reading Rekordbox XML…".to_owned()));
        let rb_tracks = parse_rekordbox_xml(Path::new(&xml_path))?;
        let rb_by_path: HashMap<&str, _> = rb_tracks
            .iter()
            .map(|t| (t.canonical_path.as_str(), t))
            .collect();
        let rb_missing_by_stem = build_missing_stem_index(&rb_tracks);

        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let mut updated_count = 0usize;
        let mut skipped_locked_count = 0usize;
        let mut failed = Vec::new();

        for (idx, entry) in entries.into_iter().enumerate() {
            let field_set: HashSet<&str> = entry.fields.iter().map(String::as_str).collect();
            if field_set.is_empty() {
                continue;
            }
            let Some(track) = inner
                .state
                .tracks
                .iter_mut()
                .find(|t| t.id == entry.track_id)
            else {
                continue;
            };
            progress.advance(idx + 1, Some(total), Some(track.filename.clone()));
            let Some((rb, _)) = match_rekordbox_track(track, &rb_by_path, &rb_missing_by_stem)
            else {
                continue;
            };

            let wants_file_tag_write = field_set.contains("title")
                || field_set.contains("artist")
                || field_set.contains("album")
                || field_set.contains("year")
                || field_set.contains("genre")
                || field_set.contains("bpm")
                || field_set.contains("key")
                || field_set.contains("label");

            if wants_file_tag_write && !is_id3_standard_format(&track.format) {
                skipped_locked_count += 1;
                continue;
            }

            let file_path = Path::new(&track.canonical_path);
            let mut next_title = None;
            let mut next_artist = None;
            let mut next_album = None;
            let mut next_year = None;
            let mut next_genre = None;
            let mut next_bpm = None;
            let mut next_key = None;
            let mut next_label = None;
            let mut changed = false;

            if field_set.contains("title")
                && let Some(ref v) = rb.title
            {
                next_title = Some(v.clone());
                changed = true;
            }
            if field_set.contains("artist")
                && let Some(ref v) = rb.artist
            {
                next_artist = Some(v.clone());
                changed = true;
            }
            if field_set.contains("album")
                && let Some(ref v) = rb.album
            {
                next_album = Some(v.clone());
                changed = true;
            }
            if field_set.contains("year")
                && let Some(v) = rb.year
            {
                next_year = Some(v);
                changed = true;
            }
            if field_set.contains("genre")
                && let Some(ref v) = rb.genre
            {
                next_genre = Some(v.clone());
                changed = true;
            }
            if field_set.contains("bpm")
                && let Some(v) = rb.bpm
            {
                next_bpm = Some(v);
                changed = true;
            }
            if field_set.contains("key")
                && let Some(ref v) = rb.musical_key
            {
                next_key = Some(v.clone());
                changed = true;
            }
            if field_set.contains("label")
                && let Some(ref v) = rb.label
            {
                next_label = Some(v.clone());
                changed = true;
            }

            if !changed {
                continue;
            }

            if track.availability == TrackAvailability::Available && file_path.exists() {
                if (next_title.is_some()
                    || next_artist.is_some()
                    || next_album.is_some()
                    || next_year.is_some())
                    && let Err(err) = write_metadata_to_file(
                        file_path,
                        next_title.as_deref(),
                        next_artist.as_deref(),
                        next_album.as_deref(),
                        next_year,
                    )
                {
                    failed.push(format!("{}: {err}", track.filename));
                    continue;
                }
                if let Some(ref g) = next_genre {
                    let genres_slice = std::slice::from_ref(g);
                    if let Err(err) = write_genre_tags_to_file(file_path, genres_slice) {
                        failed.push(format!("{}: {err}", track.filename));
                        continue;
                    }
                }
                if (next_bpm.is_some() || next_key.is_some() || next_label.is_some())
                    && let Err(err) = write_dj_tags_to_file(
                        file_path,
                        next_bpm,
                        next_key.as_deref(),
                        next_label.as_deref(),
                    )
                {
                    failed.push(format!("{}: {err}", track.filename));
                    continue;
                }
            }

            if let Some(v) = next_title {
                track.title = Some(v);
            }
            if let Some(v) = next_artist {
                track.artist = Some(v);
            }
            if let Some(v) = next_album {
                track.release_album = Some(v);
            }
            if let Some(v) = next_year {
                track.year = Some(v);
            }
            if let Some(v) = next_bpm {
                track.bpm = Some(v);
            }
            if let Some(v) = next_key {
                track.musical_key = Some(v);
            }
            if let Some(v) = next_label {
                track.label = Some(v);
            }
            if let Some(g) = next_genre {
                track.original_genres = vec![g];
                // Clear approved override so pulled Rekordbox genre flows through Gordium's taxonomy/review rules.
                track.approved_genre_id = None;
                track.source_tags_changed = false;
            }
            updated_count += 1;
        }

        if updated_count > 0 {
            progress.advance(total, Some(total), Some("Saving library…".to_owned()));
            Self::commit(
                &mut inner,
                Some(format!(
                    "Pull Rekordbox metadata for {updated_count} track(s)"
                )),
                Vec::new(),
                before,
            )?;
            Self::refresh_duplicates(&mut inner);
        }

        let snap = Self::build_snapshot(&inner);
        Ok((
            RekordboxPullReport {
                updated_count,
                skipped_locked_count,
                failed,
            },
            snap,
        ))
    }

    pub fn export_rekordbox_with_progress(
        &self,
        output_path_override: Option<String>,
        progress: &ProgressReporter,
    ) -> Result<RekordboxExportReport, String> {
        progress.start(None, Some("Writing XML…".to_owned()));
        let (source_xml, output_path, tracks, genres) = {
            let inner = self.lock()?;
            if !inner.state.rekordbox.enabled {
                return Err("Rekordbox connector is disabled in Settings.".to_owned());
            }
            let src = inner.state.rekordbox.xml_path.clone();
            let out_str = output_path_override
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .or_else(|| inner.state.rekordbox.export_xml_path.clone())
                .or_else(|| {
                    src.as_deref().map(|p| {
                        let parent = Path::new(p).parent().unwrap_or_else(|| Path::new("."));
                        parent
                            .join("gordium-rekordbox.xml")
                            .to_string_lossy()
                            .into_owned()
                    })
                })
                .ok_or_else(|| {
                    "Set a Rekordbox XML or Export XML path in Settings first.".to_owned()
                })?;
            (
                src.map(PathBuf::from),
                PathBuf::from(out_str),
                inner.state.tracks.clone(),
                inner.state.genres.clone(),
            )
        };

        export_rekordbox_xml(source_xml.as_deref(), &output_path, &tracks, &genres)
    }
}
