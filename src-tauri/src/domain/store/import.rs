use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;
use walkdir::WalkDir;

use super::super::audio::{
    self, format_label_for_path, is_supported_audio_extension, read_track_metadata,
};
use super::super::model::{
    ImpactPreview, ImportRoot, ImportSummary, RescanSummary, TrackAvailability, TrackRecord,
    WorkspaceSnapshot,
};
use super::super::progress::ProgressReporter;
use super::LibraryStore;
use super::persistence::now_ms;

impl LibraryStore {
    #[cfg(test)]
    pub fn import_root(
        &self,
        raw_path: &str,
    ) -> Result<(ImportSummary, WorkspaceSnapshot), String> {
        self.import_root_with_progress(raw_path, &ProgressReporter::noop())
    }

    pub fn import_root_with_progress(
        &self,
        raw_path: &str,
        progress: &ProgressReporter,
    ) -> Result<(ImportSummary, WorkspaceSnapshot), String> {
        let input_path = PathBuf::from(raw_path.trim());
        if raw_path.trim().is_empty() || !input_path.exists() || !input_path.is_dir() {
            return Err("Selected folder does not exist or is not a directory.".to_owned());
        }
        let canonical_root = fs::canonicalize(&input_path)
            .map_err(|e| format!("Unable to resolve folder path: {e}"))?;
        let canonical_root_str = canonical_root.to_string_lossy().into_owned();

        progress.start(None, Some("Scanning folder…".to_owned()));

        // Collect supported audio files outside the lock so disk reads stay responsive.
        let mut discovered_paths = Vec::new();
        for entry in WalkDir::new(&canonical_root).follow_links(false) {
            let Ok(entry) = entry else {
                continue;
            };
            if !entry.file_type().is_file() {
                continue;
            }
            if is_supported_audio_extension(entry.path()) {
                discovered_paths.push(entry.into_path());
            }
        }
        discovered_paths.sort();

        struct ScannedFile {
            canonical_path: String,
            filename: String,
            folder_path: String,
            format: String,
            info: audio::ProbedTrackInfo,
        }

        let total = discovered_paths.len();
        progress.advance(0, Some(total), Some("Reading audio files…".to_owned()));
        let mut scanned = Vec::with_capacity(total);
        for (idx, path) in discovered_paths.into_iter().enumerate() {
            let Ok(canon) = fs::canonicalize(&path) else {
                continue;
            };
            let filename = canon
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            progress.advance(idx + 1, Some(total), Some(filename.clone()));
            let folder_path = canon
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let format = format_label_for_path(&canon);
            let info = read_track_metadata(&canon);
            scanned.push(ScannedFile {
                canonical_path: canon.to_string_lossy().into_owned(),
                filename,
                folder_path,
                format,
                info,
            });
        }

        let mut inner = self.lock()?;
        let before = inner.state.clone();

        let root = if let Some(existing) = inner
            .state
            .roots
            .iter()
            .find(|r| r.path == canonical_root_str)
            .cloned()
        {
            existing
        } else {
            let new_root = ImportRoot {
                id: Uuid::new_v4().to_string(),
                path: canonical_root_str.clone(),
                added_at_ms: now_ms(),
            };
            inner.state.roots.push(new_root.clone());
            new_root
        };

        let mut existing_index: HashMap<String, usize> = inner
            .state
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.canonical_path.clone(), i))
            .collect();

        let mut added = 0usize;
        let mut updated = 0usize;
        let mut duplicates_skipped = 0usize;
        let mut unreadable = 0usize;

        for file in scanned {
            if matches!(file.info.availability, TrackAvailability::Unreadable { .. }) {
                unreadable += 1;
            }
            if let Some(&idx) = existing_index.get(&file.canonical_path) {
                let track = &mut inner.state.tracks[idx];
                // Track already imported (e.g. overlapping root); keep original decisions intact.
                let tags_changed = track.original_genres != file.info.original_genres;
                if track.availability != file.info.availability
                    || track.file_size != file.info.file_size
                    || track.modified_ms != file.info.modified_ms
                    || tags_changed
                {
                    if tags_changed {
                        if track.previous_original_genres.is_none() {
                            track.previous_original_genres = Some(track.original_genres.clone());
                        }
                        track.original_genres = file.info.original_genres;
                        track.source_tags_changed = true;
                    }
                    track.title = file.info.title;
                    track.artist = file.info.artist;
                    track.duration_secs = file.info.duration_secs;
                    track.detected_container = file.info.detected_container;
                    track.extension_mismatch = file.info.extension_mismatch;
                    track.codec = file.info.codec;
                    track.sample_rate_hz = file.info.sample_rate_hz;
                    track.bit_depth = file.info.bit_depth;
                    track.bitrate_kbps = file.info.bitrate_kbps;
                    track.bitrate_kind = file.info.bitrate_kind;
                    track.channels = file.info.channels;
                    if track.file_size != file.info.file_size
                        || track.modified_ms != file.info.modified_ms
                    {
                        track.integrated_lufs = None;
                        track.true_peak_dbtp = None;
                    }
                    track.replay_gain_db = file.info.replay_gain_db;
                    track.has_artwork = file.info.has_artwork;
                    track.availability = file.info.availability;
                    track.file_size = file.info.file_size;
                    track.modified_ms = file.info.modified_ms;
                    updated += 1;
                } else {
                    duplicates_skipped += 1;
                }
            } else {
                let idx = inner.state.tracks.len();
                let record = TrackRecord {
                    id: Uuid::new_v4().to_string(),
                    canonical_path: file.canonical_path.clone(),
                    root_id: root.id.clone(),
                    filename: file.filename,
                    folder_path: file.folder_path,
                    title: file.info.title,
                    artist: file.info.artist,
                    mix: None,
                    release_album: None,
                    label: None,
                    year: None,
                    bpm: None,
                    musical_key: None,
                    source_links: Vec::new(),
                    playback_reports: Vec::new(),
                    duration_secs: file.info.duration_secs,
                    format: file.format,
                    detected_container: file.info.detected_container,
                    extension_mismatch: file.info.extension_mismatch,
                    codec: file.info.codec,
                    sample_rate_hz: file.info.sample_rate_hz,
                    bit_depth: file.info.bit_depth,
                    bitrate_kbps: file.info.bitrate_kbps,
                    bitrate_kind: file.info.bitrate_kind,
                    channels: file.info.channels,
                    has_artwork: file.info.has_artwork,
                    integrated_lufs: None,
                    true_peak_dbtp: None,
                    replay_gain_db: file.info.replay_gain_db,
                    legacy_artwork_data_url: None,
                    original_genres: file.info.original_genres,
                    previous_original_genres: None,
                    source_tags_changed: false,
                    approved_genre_id: None,
                    swipe_deferred: false,
                    availability: file.info.availability,
                    file_size: file.info.file_size,
                    modified_ms: file.info.modified_ms,
                };
                existing_index.insert(file.canonical_path, idx);
                inner.state.tracks.push(record);
                added += 1;
            }
        }

        // Import is not a destructive taxonomy edit; persist directly without pushing undo.
        progress.advance(total, Some(total), Some("Saving library…".to_owned()));
        Self::commit(&mut inner, None, Vec::new(), before)?;
        Self::refresh_duplicates(&mut inner);

        let summary = ImportSummary {
            root,
            added,
            updated,
            duplicates_skipped,
            unreadable,
            duplicate_groups: inner.duplicate_groups.len(),
        };
        Ok((summary, Self::build_snapshot(&inner)))
    }

    pub fn preview_remove_root(&self, root_id: &str) -> Result<ImpactPreview, String> {
        let inner = self.lock()?;
        let root = inner
            .state
            .roots
            .iter()
            .find(|r| r.id == root_id)
            .ok_or_else(|| "Folder root not found.".to_owned())?;

        let remaining_roots: Vec<&ImportRoot> = inner
            .state
            .roots
            .iter()
            .filter(|r| r.id != root_id)
            .collect();

        let mut removed_names = Vec::new();
        let mut preserved_count = 0usize;

        for track in &inner.state.tracks {
            if track.root_id != root_id {
                continue;
            }
            let track_path = Path::new(&track.canonical_path);
            let covered_by_other = remaining_roots
                .iter()
                .any(|other| track_path.starts_with(Path::new(&other.path)));
            if covered_by_other {
                preserved_count += 1;
            } else {
                removed_names.push(
                    track
                        .title
                        .clone()
                        .unwrap_or_else(|| track.filename.clone()),
                );
            }
        }

        let folder_label = Path::new(&root.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| root.path.clone());

        let mut conflict_warnings = Vec::new();
        if preserved_count > 0 {
            conflict_warnings.push(format!(
                "{preserved_count} track(s) are also inside another imported folder and will be kept with their decisions."
            ));
        }

        Ok(ImpactPreview {
            title: format!("Remove folder \"{folder_label}\" from Gordium"),
            affected_track_count: removed_names.len(),
            affected_track_names: removed_names.into_iter().take(12).collect(),
            affected_child_count: 0,
            affected_rule_count: 0,
            affected_pin_count: 0,
            newly_matched_track_count: 0,
            conflict_warnings,
        })
    }

    pub fn remove_root(&self, root_id: &str) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let root = inner
            .state
            .roots
            .iter()
            .find(|r| r.id == root_id)
            .cloned()
            .ok_or_else(|| "Folder root not found.".to_owned())?;

        let folder_label = Path::new(&root.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| root.path.clone());

        let before = inner.state.clone();
        let remaining_roots: Vec<ImportRoot> = inner
            .state
            .roots
            .iter()
            .filter(|r| r.id != root_id)
            .cloned()
            .collect();

        let mut kept_tracks = Vec::with_capacity(inner.state.tracks.len());
        for mut track in inner.state.tracks.drain(..) {
            if track.root_id == root_id {
                let track_path = PathBuf::from(&track.canonical_path);
                if let Some(other) = remaining_roots
                    .iter()
                    .find(|other| track_path.starts_with(Path::new(&other.path)))
                {
                    track.root_id = other.id.clone();
                    kept_tracks.push(track);
                }
            } else {
                kept_tracks.push(track);
            }
        }

        inner.state.roots = remaining_roots;
        inner.state.tracks = kept_tracks;

        Self::commit(
            &mut inner,
            Some(format!("Remove folder \"{folder_label}\"")),
            Vec::new(),
            before,
        )?;
        Self::refresh_duplicates(&mut inner);
        Ok(Self::build_snapshot(&inner))
    }

    #[cfg(test)]
    pub fn rescan_all(&self) -> Result<(RescanSummary, WorkspaceSnapshot), String> {
        self.rescan_all_with_progress(&ProgressReporter::noop())
    }

    pub fn rescan_all_with_progress(
        &self,
        progress: &ProgressReporter,
    ) -> Result<(RescanSummary, WorkspaceSnapshot), String> {
        progress.start(None, Some("Scanning folders…".to_owned()));
        let roots: Vec<ImportRoot> = {
            let inner = self.lock()?;
            inner.state.roots.clone()
        };

        let mut discovered_by_canon: HashMap<String, (String, PathBuf)> = HashMap::new();
        for root in &roots {
            let root_path = PathBuf::from(&root.path);
            if !root_path.exists() || !root_path.is_dir() {
                continue;
            }
            for entry in WalkDir::new(&root_path).follow_links(false) {
                let Ok(entry) = entry else {
                    continue;
                };
                if !entry.file_type().is_file() || !is_supported_audio_extension(entry.path()) {
                    continue;
                }
                if let Ok(canon) = fs::canonicalize(entry.path()) {
                    discovered_by_canon
                        .entry(canon.to_string_lossy().into_owned())
                        .or_insert_with(|| (root.id.clone(), canon));
                }
            }
        }

        let existing_paths: Vec<(String, String)> = {
            let inner = self.lock()?;
            inner
                .state
                .tracks
                .iter()
                .map(|t| (t.id.clone(), t.canonical_path.clone()))
                .collect()
        };

        let existing_canon_set: HashSet<String> = {
            let inner = self.lock()?;
            inner
                .state
                .tracks
                .iter()
                .map(|t| t.canonical_path.clone())
                .collect()
        };

        let new_paths: Vec<(String, String, PathBuf)> = discovered_by_canon
            .into_iter()
            .filter(|(canon_str, _)| !existing_canon_set.contains(canon_str))
            .map(|(canon_str, (root_id, path))| (canon_str, root_id, path))
            .collect();
        let total = existing_paths.len() + new_paths.len();
        let mut step = 0usize;

        let mut probed_existing = HashMap::new();
        for (id, canon_str) in existing_paths {
            let p = PathBuf::from(&canon_str);
            step += 1;
            let name = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            progress.advance(step, Some(total), Some(name));
            if p.exists() && p.is_file() {
                probed_existing.insert(id, read_track_metadata(&p));
            }
        }

        let mut newly_probed = Vec::new();
        for (canon_str, root_id, path) in new_paths {
            let filename = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            step += 1;
            progress.advance(step, Some(total), Some(filename.clone()));
            let folder_path = path
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let format = format_label_for_path(&path);
            let info = read_track_metadata(&path);
            newly_probed.push((root_id, canon_str, filename, folder_path, format, info));
        }

        let mut inner = self.lock()?;
        let before = inner.state.clone();

        let mut updated = 0usize;
        let mut marked_offline = 0usize;
        let mut tags_changed = 0usize;
        let mut unreadable = 0usize;

        for track in &mut inner.state.tracks {
            if let Some(info) = probed_existing.remove(&track.id) {
                if matches!(info.availability, TrackAvailability::Unreadable { .. }) {
                    unreadable += 1;
                }
                let changed = track.original_genres != info.original_genres;
                if changed {
                    if track.previous_original_genres.is_none() {
                        track.previous_original_genres = Some(track.original_genres.clone());
                    }
                    track.original_genres = info.original_genres;
                    track.source_tags_changed = true;
                    tags_changed += 1;
                }
                if track.availability != info.availability
                    || track.file_size != info.file_size
                    || track.modified_ms != info.modified_ms
                    || track.codec != info.codec
                    || (track.duration_secs.unwrap_or(-1.0) - info.duration_secs.unwrap_or(-1.0))
                        .abs()
                        > 0.5
                    || changed
                {
                    track.title = info.title;
                    track.artist = info.artist;
                    track.duration_secs = info.duration_secs;
                    track.detected_container = info.detected_container;
                    track.extension_mismatch = info.extension_mismatch;
                    track.codec = info.codec;
                    track.sample_rate_hz = info.sample_rate_hz;
                    track.bit_depth = info.bit_depth;
                    track.bitrate_kbps = info.bitrate_kbps;
                    track.bitrate_kind = info.bitrate_kind;
                    track.channels = info.channels;
                    if track.file_size != info.file_size || track.modified_ms != info.modified_ms {
                        track.integrated_lufs = None;
                        track.true_peak_dbtp = None;
                    }
                    track.replay_gain_db = info.replay_gain_db;
                    track.has_artwork = info.has_artwork;
                    track.availability = info.availability;
                    track.file_size = info.file_size;
                    track.modified_ms = info.modified_ms;
                    updated += 1;
                }
            } else {
                if track.availability != TrackAvailability::Offline {
                    track.availability = TrackAvailability::Offline;
                    marked_offline += 1;
                }
            }
        }

        let mut newly_added = 0usize;
        for (root_id, canon_str, filename, folder_path, format, info) in newly_probed {
            if matches!(info.availability, TrackAvailability::Unreadable { .. }) {
                unreadable += 1;
            }
            inner.state.tracks.push(TrackRecord {
                id: Uuid::new_v4().to_string(),
                canonical_path: canon_str,
                root_id,
                filename,
                folder_path,
                title: info.title,
                artist: info.artist,
                mix: None,
                release_album: None,
                label: None,
                year: None,
                bpm: None,
                musical_key: None,
                source_links: Vec::new(),
                playback_reports: Vec::new(),
                duration_secs: info.duration_secs,
                format,
                detected_container: info.detected_container,
                extension_mismatch: info.extension_mismatch,
                codec: info.codec,
                sample_rate_hz: info.sample_rate_hz,
                bit_depth: info.bit_depth,
                bitrate_kbps: info.bitrate_kbps,
                bitrate_kind: info.bitrate_kind,
                channels: info.channels,
                has_artwork: info.has_artwork,
                integrated_lufs: None,
                true_peak_dbtp: None,
                replay_gain_db: info.replay_gain_db,
                legacy_artwork_data_url: None,
                original_genres: info.original_genres,
                previous_original_genres: None,
                source_tags_changed: false,
                approved_genre_id: None,
                swipe_deferred: false,
                availability: info.availability,
                file_size: info.file_size,
                modified_ms: info.modified_ms,
            });
            newly_added += 1;
        }

        progress.advance(total, Some(total), Some("Saving library…".to_owned()));
        Self::commit(&mut inner, None, Vec::new(), before)?;
        Self::refresh_duplicates(&mut inner);

        let summary = RescanSummary {
            updated,
            newly_added,
            marked_offline,
            tags_changed,
            unreadable,
            duplicate_groups: inner.duplicate_groups.len(),
        };
        Ok((summary, Self::build_snapshot(&inner)))
    }

    pub fn retry_track_availability(&self, track_id: &str) -> Result<WorkspaceSnapshot, String> {
        let path = self.get_track_path(track_id)?;
        let probed = if path.exists() && path.is_file() {
            Some(read_track_metadata(&path))
        } else {
            None
        };

        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let track = inner
            .state
            .tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;

        if let Some(info) = probed {
            track.title = info.title;
            track.artist = info.artist;
            track.duration_secs = info.duration_secs;
            track.detected_container = info.detected_container;
            track.extension_mismatch = info.extension_mismatch;
            track.codec = info.codec;
            track.sample_rate_hz = info.sample_rate_hz;
            track.bit_depth = info.bit_depth;
            track.bitrate_kbps = info.bitrate_kbps;
            track.bitrate_kind = info.bitrate_kind;
            track.channels = info.channels;
            track.has_artwork = info.has_artwork;
            track.availability = info.availability;
            track.file_size = info.file_size;
            track.modified_ms = info.modified_ms;
        } else {
            track.availability = TrackAvailability::Offline;
        }

        Self::commit(&mut inner, None, Vec::new(), before)?;
        Ok(Self::build_snapshot(&inner))
    }
}
