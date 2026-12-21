use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use uuid::Uuid;
use walkdir::WalkDir;

use super::audio::{
    extract_waveform, format_label_for_path, is_id3_standard_format, is_supported_audio_extension,
    read_track_metadata, write_genre_tags_to_file, write_metadata_to_file,
};
use super::metadata::{build_source_link, suggest_metadata_from_filename};
use super::model::{
    GenreNode, GenreRule, ImpactPreview, ImportRoot, ImportSummary, LibraryState,
    MAX_PINNED_GENRES, ParsedMetadataSuggestion, PlaybackReport, PlaybackReportStatus,
    RescanSummary, ResolutionAction, ResolutionRequest, RuleKind, SCHEMA_VERSION, SourceLinkKind,
    TrackAvailability, TrackMetadataUpdate, TrackRecord, UndoResult, WaveformData,
    WorkspaceSnapshot,
};
use super::resolution::{
    clean_display_name, collect_descendant_ids, compute_workspace_views, normalize_label,
    resolve_track,
};

const MAX_UNDO_HISTORY: usize = 50;
const MAX_WAVEFORM_CACHE_ENTRIES: usize = 256;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
struct UndoEntry {
    label: String,
    snapshot: LibraryState,
    created_genre_ids: Vec<String>,
}

struct StoreInner {
    state: LibraryState,
    undo_stack: Vec<UndoEntry>,
    state_path: PathBuf,
}

pub struct LibraryStore {
    inner: Mutex<StoreInner>,
    waveform_cache: Mutex<HashMap<String, WaveformData>>,
}

impl LibraryStore {
    pub fn open(state_path: PathBuf) -> Result<Self, String> {
        let state = if state_path.exists() {
            let content = fs::read_to_string(&state_path)
                .map_err(|e| format!("Failed to read library state: {e}"))?;
            let mut loaded: LibraryState = serde_json::from_str(&content)
                .map_err(|e| format!("Failed to parse library state: {e}"))?;
            loaded.schema_version = SCHEMA_VERSION;
            loaded
        } else {
            LibraryState::default()
        };

        Ok(Self {
            inner: Mutex::new(StoreInner {
                state,
                undo_stack: Vec::new(),
                state_path,
            }),
            waveform_cache: Mutex::new(HashMap::new()),
        })
    }

    fn persist_state(path: &Path, state: &LibraryState) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create app data directory: {e}"))?;
        }
        let serialized = serde_json::to_string_pretty(state)
            .map_err(|e| format!("Failed to serialize library state: {e}"))?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, serialized)
            .map_err(|e| format!("Failed to write temporary state file: {e}"))?;
        fs::rename(&tmp_path, path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Failed to commit state file: {e}")
        })?;
        Ok(())
    }

    fn build_snapshot(inner: &StoreInner) -> WorkspaceSnapshot {
        let (tracks, genres, review_groups, counts) =
            compute_workspace_views(&inner.state.tracks, &inner.state.genres, &inner.state.rules);
        WorkspaceSnapshot {
            roots: inner.state.roots.clone(),
            tracks,
            genres,
            rules: inner.state.rules.clone(),
            review_groups,
            pinned_genre_ids: inner.state.pinned_genre_ids.clone(),
            counts,
            undo_label: inner.undo_stack.last().map(|u| u.label.clone()),
            undo_count: inner.undo_stack.len(),
        }
    }

    fn commit(
        inner: &mut StoreInner,
        undo_label: Option<String>,
        created_genre_ids: Vec<String>,
        before: LibraryState,
    ) -> Result<(), String> {
        if let Err(err) = Self::persist_state(&inner.state_path, &inner.state) {
            inner.state = before;
            return Err(err);
        }
        if let Some(label) = undo_label {
            inner.undo_stack.push(UndoEntry {
                label,
                snapshot: before,
                created_genre_ids,
            });
            if inner.undo_stack.len() > MAX_UNDO_HISTORY {
                inner.undo_stack.remove(0);
            }
        }
        Ok(())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, StoreInner>, String> {
        self.inner
            .lock()
            .map_err(|_| "Internal library state lock error".to_owned())
    }

    fn validate_sibling_unique(
        genres: &[GenreNode],
        name: &str,
        parent_id: Option<&str>,
        exclude_id: Option<&str>,
    ) -> Result<String, String> {
        let cleaned = clean_display_name(name);
        if cleaned.is_empty() {
            return Err("Genre name cannot be blank.".to_owned());
        }
        let norm = normalize_label(&cleaned);
        let duplicate = genres.iter().any(|g| {
            if exclude_id.is_some_and(|ex| ex == g.id) {
                return false;
            }
            g.parent_id.as_deref() == parent_id && normalize_label(&g.name) == norm
        });
        if duplicate {
            return Err(format!(
                "A genre named \"{cleaned}\" already exists at this level."
            ));
        }
        Ok(cleaned)
    }

    pub fn get_snapshot(&self) -> Result<WorkspaceSnapshot, String> {
        let inner = self.lock()?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn get_track_path(&self, track_id: &str) -> Result<PathBuf, String> {
        let inner = self.lock()?;
        let track = inner
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or_else(|| "Track not found.".to_owned())?;
        Ok(PathBuf::from(&track.canonical_path))
    }

    pub fn get_track_waveform(
        &self,
        track_id: &str,
        buckets: usize,
    ) -> Result<WaveformData, String> {
        let buckets = buckets.clamp(16, 200);
        let cache_key = format!("{track_id}:{buckets}");
        if let Ok(cache) = self.waveform_cache.lock()
            && let Some(cached) = cache.get(&cache_key)
        {
            return Ok(cached.clone());
        }
        let path = self.get_track_path(track_id)?;
        if !path.exists() {
            return Err("Audio file is currently offline or missing.".to_owned());
        }
        let data = extract_waveform(&path, buckets)?;
        if let Ok(mut cache) = self.waveform_cache.lock() {
            if cache.len() >= MAX_WAVEFORM_CACHE_ENTRIES && !cache.contains_key(&cache_key) {
                cache.clear();
            }
            cache.insert(cache_key, data.clone());
        }
        Ok(data)
    }

    pub fn import_root(
        &self,
        raw_path: &str,
    ) -> Result<(ImportSummary, WorkspaceSnapshot), String> {
        let input_path = PathBuf::from(raw_path.trim());
        if raw_path.trim().is_empty() || !input_path.exists() || !input_path.is_dir() {
            return Err("Selected folder does not exist or is not a directory.".to_owned());
        }
        let canonical_root = fs::canonicalize(&input_path)
            .map_err(|e| format!("Unable to resolve folder path: {e}"))?;
        let canonical_root_str = canonical_root.to_string_lossy().into_owned();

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
            info: super::audio::ProbedTrackInfo,
        }

        let mut scanned = Vec::with_capacity(discovered_paths.len());
        for path in discovered_paths {
            let Ok(canon) = fs::canonicalize(&path) else {
                continue;
            };
            let filename = canon
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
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
                    track.artwork_data_url = file.info.artwork_data_url;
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
                    artwork_data_url: file.info.artwork_data_url,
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
        Self::commit(&mut inner, None, Vec::new(), before)?;

        let summary = ImportSummary {
            root,
            added,
            updated,
            duplicates_skipped,
            unreadable,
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
        Ok(Self::build_snapshot(&inner))
    }

    pub fn rescan_all(&self) -> Result<(RescanSummary, WorkspaceSnapshot), String> {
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

        let mut probed_existing = HashMap::new();
        for (id, canon_str) in existing_paths {
            let p = PathBuf::from(&canon_str);
            if p.exists() && p.is_file() {
                probed_existing.insert(id, read_track_metadata(&p));
            }
        }

        let existing_canon_set: HashSet<String> = {
            let inner = self.lock()?;
            inner
                .state
                .tracks
                .iter()
                .map(|t| t.canonical_path.clone())
                .collect()
        };

        let mut newly_probed = Vec::new();
        for (canon_str, (root_id, path)) in discovered_by_canon {
            if !existing_canon_set.contains(&canon_str) {
                let filename = path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let folder_path = path
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let format = format_label_for_path(&path);
                let info = read_track_metadata(&path);
                newly_probed.push((root_id, canon_str, filename, folder_path, format, info));
            }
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
                    track.artwork_data_url = info.artwork_data_url;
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
                artwork_data_url: info.artwork_data_url,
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

        Self::commit(&mut inner, None, Vec::new(), before)?;

        let summary = RescanSummary {
            updated,
            newly_added,
            marked_offline,
            tags_changed,
            unreadable,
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
            track.artwork_data_url = info.artwork_data_url;
            track.availability = info.availability;
            track.file_size = info.file_size;
            track.modified_ms = info.modified_ms;
        } else {
            track.availability = TrackAvailability::Offline;
        }

        Self::commit(&mut inner, None, Vec::new(), before)?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn seed_example_genres(&self) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        if !inner.state.genres.is_empty() {
            return Err("Examples can only be added to an empty genre tree.".to_owned());
        }
        let before = inner.state.clone();
        let mut created = Vec::new();
        for (i, name) in ["House", "Techno", "Breaks"].iter().enumerate() {
            let id = Uuid::new_v4().to_string();
            created.push(id.clone());
            inner.state.genres.push(GenreNode {
                id,
                name: (*name).to_owned(),
                parent_id: None,
                sort_order: i as i32,
            });
        }
        Self::commit(
            &mut inner,
            Some("Add example genres".to_owned()),
            created,
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn create_genre(
        &self,
        name: &str,
        parent_id: Option<String>,
    ) -> Result<(GenreNode, WorkspaceSnapshot), String> {
        let mut inner = self.lock()?;
        if let Some(ref pid) = parent_id
            && !inner.state.genres.iter().any(|g| g.id == *pid)
        {
            return Err("Selected parent genre does not exist.".to_owned());
        }
        let cleaned =
            Self::validate_sibling_unique(&inner.state.genres, name, parent_id.as_deref(), None)?;

        let before = inner.state.clone();
        let next_order = inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id == parent_id)
            .map(|g| g.sort_order + 1)
            .max()
            .unwrap_or(0);

        let node = GenreNode {
            id: Uuid::new_v4().to_string(),
            name: cleaned.clone(),
            parent_id,
            sort_order: next_order,
        };
        let created_id = node.id.clone();
        inner.state.genres.push(node.clone());
        Self::commit(
            &mut inner,
            Some(format!("Add genre \"{cleaned}\"")),
            vec![created_id],
            before,
        )?;
        Ok((node, Self::build_snapshot(&inner)))
    }

    pub fn rename_genre(
        &self,
        genre_id: &str,
        new_name: &str,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let parent_id = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == genre_id)
            .ok_or_else(|| "Genre not found.".to_owned())?
            .parent_id
            .clone();
        let cleaned = Self::validate_sibling_unique(
            &inner.state.genres,
            new_name,
            parent_id.as_deref(),
            Some(genre_id),
        )?;

        let before = inner.state.clone();
        let mut old_name = String::new();
        if let Some(node) = inner.state.genres.iter_mut().find(|g| g.id == genre_id) {
            old_name = node.name.clone();
            node.name = cleaned.clone();
        }
        // Write the renamed genre directly to standard files that have it approved.
        for track in &mut inner.state.tracks {
            if track.approved_genre_id.as_deref() == Some(genre_id)
                && is_id3_standard_format(&track.format)
                && track.availability == TrackAvailability::Available
            {
                let p = Path::new(&track.canonical_path);
                if p.exists() {
                    if let Err(err) = write_genre_tags_to_file(p, std::slice::from_ref(&cleaned)) {
                        inner.state = before;
                        return Err(err);
                    }
                    track.original_genres = vec![cleaned.clone()];
                    track.source_tags_changed = false;
                }
            }
        }
        Self::commit(
            &mut inner,
            Some(format!("Rename \"{old_name}\" to \"{cleaned}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn move_genre(
        &self,
        genre_id: &str,
        new_parent_id: Option<String>,
        new_index: Option<usize>,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let target_genre = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == genre_id)
            .cloned()
            .ok_or_else(|| "Genre not found.".to_owned())?;

        if let Some(ref pid) = new_parent_id {
            if pid == genre_id {
                return Err("A genre cannot be moved inside itself.".to_owned());
            }
            if !inner.state.genres.iter().any(|g| g.id == *pid) {
                return Err("Destination parent genre does not exist.".to_owned());
            }
            let descendants = collect_descendant_ids(genre_id, &inner.state.genres);
            if descendants.contains(pid) {
                return Err("Cannot move a genre into one of its descendants.".to_owned());
            }
        }

        Self::validate_sibling_unique(
            &inner.state.genres,
            &target_genre.name,
            new_parent_id.as_deref(),
            Some(genre_id),
        )?;

        let before = inner.state.clone();
        if let Some(node) = inner.state.genres.iter_mut().find(|g| g.id == genre_id) {
            node.parent_id = new_parent_id.clone();
        }

        // Re-sequence sibling sort_order deterministically.
        let mut siblings: Vec<(usize, i32, String)> = inner
            .state
            .genres
            .iter()
            .enumerate()
            .filter(|(_, g)| g.parent_id == new_parent_id && g.id != genre_id)
            .map(|(idx, g)| (idx, g.sort_order, g.name.to_lowercase()))
            .collect();
        siblings.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));

        let mut ordered_indices: Vec<usize> = siblings.into_iter().map(|(idx, _, _)| idx).collect();
        if let Some(self_idx) = inner.state.genres.iter().position(|g| g.id == genre_id) {
            let insert_at = new_index
                .unwrap_or(ordered_indices.len())
                .min(ordered_indices.len());
            ordered_indices.insert(insert_at, self_idx);
        }
        for (order, idx) in ordered_indices.into_iter().enumerate() {
            inner.state.genres[idx].sort_order = order as i32;
        }

        Self::commit(
            &mut inner,
            Some(format!("Move genre \"{}\"", target_genre.name)),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn preview_merge_genre(
        &self,
        source_id: &str,
        target_id: &str,
    ) -> Result<ImpactPreview, String> {
        let inner = self.lock()?;
        Self::preview_merge_genre_inner(&inner, source_id, target_id)
    }

    fn preview_merge_genre_inner(
        inner: &StoreInner,
        source_id: &str,
        target_id: &str,
    ) -> Result<ImpactPreview, String> {
        let source = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == source_id)
            .ok_or_else(|| "Source genre not found.".to_owned())?;
        let target = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == target_id)
            .ok_or_else(|| "Target genre not found.".to_owned())?;
        if source_id == target_id {
            return Err("Cannot merge a genre into itself.".to_owned());
        }
        let descendants = collect_descendant_ids(source_id, &inner.state.genres);
        if descendants.contains(target_id) {
            return Err("Cannot merge a parent genre into its own descendant.".to_owned());
        }

        let affected_tracks: Vec<String> = inner
            .state
            .tracks
            .iter()
            .filter(|t| t.approved_genre_id.as_deref() == Some(source_id))
            .map(|t| t.title.clone().unwrap_or_else(|| t.filename.clone()))
            .collect();
        let affected_child_count = inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id.as_deref() == Some(source_id))
            .count();
        let affected_rule_count = inner
            .state
            .rules
            .iter()
            .filter(|r| r.target_genre_id == source_id)
            .count();
        let affected_pin_count = inner
            .state
            .pinned_genre_ids
            .iter()
            .filter(|id| id.as_str() == source_id)
            .count();

        let mut conflict_warnings = Vec::new();
        for child in inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id.as_deref() == Some(source_id))
        {
            if inner.state.genres.iter().any(|g| {
                g.parent_id.as_deref() == Some(target_id)
                    && normalize_label(&g.name) == normalize_label(&child.name)
            }) {
                conflict_warnings.push(format!(
                    "Child \"{}\" collides with an existing child under \"{}\".",
                    child.name, target.name
                ));
            }
        }

        Ok(ImpactPreview {
            title: format!("Merge \"{}\" into \"{}\"", source.name, target.name),
            affected_track_count: affected_tracks.len(),
            affected_track_names: affected_tracks.into_iter().take(12).collect(),
            affected_child_count,
            affected_rule_count,
            affected_pin_count,
            newly_matched_track_count: 0,
            conflict_warnings,
        })
    }

    pub fn merge_genre(
        &self,
        source_id: &str,
        target_id: &str,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let preview = Self::preview_merge_genre_inner(&inner, source_id, target_id)?;
        if !preview.conflict_warnings.is_empty() {
            return Err(preview.conflict_warnings.join(" "));
        }
        let before = inner.state.clone();
        let source_name = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == source_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "Source genre not found.".to_owned())?;
        let target_name = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == target_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "Target genre not found.".to_owned())?;

        for track in &mut inner.state.tracks {
            if track.approved_genre_id.as_deref() == Some(source_id) {
                if is_id3_standard_format(&track.format)
                    && track.availability == TrackAvailability::Available
                {
                    let p = Path::new(&track.canonical_path);
                    if p.exists() {
                        if let Err(err) =
                            write_genre_tags_to_file(p, std::slice::from_ref(&target_name))
                        {
                            inner.state = before;
                            return Err(err);
                        }
                        track.original_genres = vec![target_name.clone()];
                        track.source_tags_changed = false;
                    }
                }
                track.approved_genre_id = Some(target_id.to_owned());
            }
        }
        for genre in &mut inner.state.genres {
            if genre.parent_id.as_deref() == Some(source_id) {
                genre.parent_id = Some(target_id.to_owned());
            }
        }
        for rule in &mut inner.state.rules {
            if rule.target_genre_id == source_id {
                rule.target_genre_id = target_id.to_owned();
            }
        }
        let mut dedup_pins = Vec::new();
        for pid in &inner.state.pinned_genre_ids {
            let mapped = if pid == source_id { target_id } else { pid };
            if !dedup_pins.contains(&mapped.to_owned()) {
                dedup_pins.push(mapped.to_owned());
            }
        }
        inner.state.pinned_genre_ids = dedup_pins;
        inner.state.genres.retain(|g| g.id != source_id);

        Self::commit(
            &mut inner,
            Some(format!("Merge \"{source_name}\" into \"{target_name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn preview_delete_genre(
        &self,
        genre_id: &str,
        reassign_to: Option<String>,
    ) -> Result<ImpactPreview, String> {
        let inner = self.lock()?;
        Self::preview_delete_genre_inner(&inner, genre_id, reassign_to)
    }

    fn preview_delete_genre_inner(
        inner: &StoreInner,
        genre_id: &str,
        reassign_to: Option<String>,
    ) -> Result<ImpactPreview, String> {
        let genre = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == genre_id)
            .ok_or_else(|| "Genre not found.".to_owned())?;

        if let Some(ref dest) = reassign_to {
            if dest == genre_id {
                return Err("Cannot reassign to the genre being removed.".to_owned());
            }
            if !inner.state.genres.iter().any(|g| g.id == *dest) {
                return Err("Reassignment destination genre does not exist.".to_owned());
            }
        }

        let affected_tracks: Vec<String> = inner
            .state
            .tracks
            .iter()
            .filter(|t| t.approved_genre_id.as_deref() == Some(genre_id))
            .map(|t| t.title.clone().unwrap_or_else(|| t.filename.clone()))
            .collect();
        let affected_child_count = inner
            .state
            .genres
            .iter()
            .filter(|g| g.parent_id.as_deref() == Some(genre_id))
            .count();
        let affected_rule_count = inner
            .state
            .rules
            .iter()
            .filter(|r| r.target_genre_id == genre_id)
            .count();
        let affected_pin_count = inner
            .state
            .pinned_genre_ids
            .iter()
            .filter(|id| id.as_str() == genre_id)
            .count();

        let mut conflict_warnings = Vec::new();
        if let Some(ref dest) = reassign_to {
            for child in inner
                .state
                .genres
                .iter()
                .filter(|g| g.parent_id.as_deref() == Some(genre_id))
            {
                if inner.state.genres.iter().any(|g| {
                    g.parent_id.as_deref() == Some(dest.as_str())
                        && normalize_label(&g.name) == normalize_label(&child.name)
                }) {
                    conflict_warnings.push(format!(
                        "Child \"{}\" collides with a sibling under the destination.",
                        child.name
                    ));
                }
            }
        } else if affected_child_count > 0 {
            let parent = genre.parent_id.as_deref();
            for child in inner
                .state
                .genres
                .iter()
                .filter(|g| g.parent_id.as_deref() == Some(genre_id))
            {
                if inner.state.genres.iter().any(|g| {
                    g.parent_id.as_deref() == parent
                        && g.id != genre_id
                        && normalize_label(&g.name) == normalize_label(&child.name)
                }) {
                    conflict_warnings.push(format!(
                        "Promoting child \"{}\" collides with an existing sibling.",
                        child.name
                    ));
                }
            }
        }

        let action_label = if let Some(ref dest) = reassign_to {
            let dest_name = inner
                .state
                .genres
                .iter()
                .find(|g| g.id == *dest)
                .map(|g| g.name.as_str())
                .unwrap_or("destination");
            format!("Remove \"{}\" and reassign to \"{dest_name}\"", genre.name)
        } else {
            format!("Remove \"{}\" (return tracks to unresolved)", genre.name)
        };

        Ok(ImpactPreview {
            title: action_label,
            affected_track_count: affected_tracks.len(),
            affected_track_names: affected_tracks.into_iter().take(12).collect(),
            affected_child_count,
            affected_rule_count,
            affected_pin_count,
            newly_matched_track_count: 0,
            conflict_warnings,
        })
    }

    pub fn delete_genre(
        &self,
        genre_id: &str,
        reassign_to: Option<String>,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let preview = Self::preview_delete_genre_inner(&inner, genre_id, reassign_to.clone())?;
        if !preview.conflict_warnings.is_empty() {
            return Err(preview.conflict_warnings.join(" "));
        }
        let before = inner.state.clone();
        let (name, parent_id) = {
            let g = inner
                .state
                .genres
                .iter()
                .find(|g| g.id == genre_id)
                .ok_or_else(|| "Genre not found.".to_owned())?;
            (g.name.clone(), g.parent_id.clone())
        };

        let reassign_name = reassign_to.as_ref().and_then(|dest| {
            inner
                .state
                .genres
                .iter()
                .find(|g| g.id == *dest)
                .map(|g| g.name.clone())
        });

        // Reassign tracks explicitly or return them to unresolved state, updating tags in place.
        for track in &mut inner.state.tracks {
            if track.approved_genre_id.as_deref() == Some(genre_id) {
                if is_id3_standard_format(&track.format)
                    && track.availability == TrackAvailability::Available
                {
                    let p = Path::new(&track.canonical_path);
                    if p.exists() {
                        let new_genres = reassign_name.clone().into_iter().collect::<Vec<_>>();
                        if let Err(err) = write_genre_tags_to_file(p, &new_genres) {
                            inner.state = before;
                            return Err(err);
                        }
                        track.original_genres = new_genres;
                        track.source_tags_changed = false;
                    }
                }
                track.approved_genre_id = reassign_to.clone();
            }
        }
        // Reparent children to reassignment destination or former parent (no silent recursive deletion).
        let child_new_parent = reassign_to.clone().or(parent_id);
        for genre in &mut inner.state.genres {
            if genre.parent_id.as_deref() == Some(genre_id) {
                genre.parent_id = child_new_parent.clone();
            }
        }
        // Update or remove rules targeting this genre.
        if let Some(ref dest) = reassign_to {
            for rule in &mut inner.state.rules {
                if rule.target_genre_id == genre_id {
                    rule.target_genre_id = dest.clone();
                }
            }
        } else {
            inner.state.rules.retain(|r| r.target_genre_id != genre_id);
        }
        // Update or remove pins targeting this genre.
        if let Some(ref dest) = reassign_to {
            let mut dedup_pins = Vec::new();
            for pid in &inner.state.pinned_genre_ids {
                let mapped = if pid == genre_id { dest } else { pid };
                if !dedup_pins.contains(&mapped.to_owned()) {
                    dedup_pins.push(mapped.to_owned());
                }
            }
            inner.state.pinned_genre_ids = dedup_pins;
        } else {
            inner.state.pinned_genre_ids.retain(|id| id != genre_id);
        }
        inner.state.genres.retain(|g| g.id != genre_id);

        Self::commit(
            &mut inner,
            Some(format!("Remove genre \"{name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn preview_resolution(&self, req: &ResolutionRequest) -> Result<ImpactPreview, String> {
        let inner = self.lock()?;
        if req.track_ids.is_empty() {
            return Err("Select at least one track to resolve.".to_owned());
        }
        let selected: HashSet<&str> = req.track_ids.iter().map(String::as_str).collect();
        let affected_names: Vec<String> = inner
            .state
            .tracks
            .iter()
            .filter(|t| selected.contains(t.id.as_str()))
            .map(|t| t.title.clone().unwrap_or_else(|| t.filename.clone()))
            .collect();

        let mut conflict_warnings = Vec::new();
        let mut newly_matched_track_count = 0usize;
        let title = match &req.decision {
            ResolutionAction::AddGenre { name, parent_id } => {
                let cleaned = Self::validate_sibling_unique(
                    &inner.state.genres,
                    name,
                    parent_id.as_deref(),
                    None,
                )?;
                let norm = normalize_label(&cleaned);

                // Warn if an existing rule already maps this normalized label elsewhere.
                for rule in &inner.state.rules {
                    if rule.normalized_source == norm {
                        conflict_warnings.push(format!(
                            "A saved rule already maps \"{}\" to another genre; creating \"{cleaned}\" will trigger conflict review for matching untagged/unapproved files.",
                            rule.source_value
                        ));
                    }
                }

                // Count unselected tracks that would newly match this exact canonical genre.
                let mut sim_genres = inner.state.genres.clone();
                sim_genres.push(GenreNode {
                    id: "__preview__".to_owned(),
                    name: cleaned.clone(),
                    parent_id: parent_id.clone(),
                    sort_order: 9999,
                });
                for track in &inner.state.tracks {
                    if selected.contains(track.id.as_str()) {
                        continue;
                    }
                    let before_res = resolve_track(track, &inner.state.genres, &inner.state.rules);
                    let after_res = resolve_track(track, &sim_genres, &inner.state.rules);
                    if before_res.resolved_genre_id().is_none()
                        && after_res.resolved_genre_id() == Some("__preview__")
                    {
                        newly_matched_track_count += 1;
                    }
                }

                if let Some(pid) = parent_id {
                    let parent_name = inner
                        .state
                        .genres
                        .iter()
                        .find(|g| g.id == *pid)
                        .map(|g| g.name.as_str())
                        .unwrap_or("parent");
                    format!("Add \"{cleaned}\" under \"{parent_name}\" and assign")
                } else {
                    format!("Add \"{cleaned}\" as top-level genre and assign")
                }
            }
            ResolutionAction::AssignExisting {
                genre_id,
                remember_rule,
            } => {
                let target = inner
                    .state
                    .genres
                    .iter()
                    .find(|g| g.id == *genre_id)
                    .ok_or_else(|| "Selected genre does not exist.".to_owned())?;
                if let Some(kind) = remember_rule {
                    let kind_label = match kind {
                        RuleKind::Alias => "alias",
                        RuleKind::BroadMapping => "broad mapping",
                    };
                    format!("Assign to \"{}\" and remember as {kind_label}", target.name)
                } else {
                    format!("Assign to \"{}\"", target.name)
                }
            }
        };

        Ok(ImpactPreview {
            title,
            affected_track_count: affected_names.len(),
            affected_track_names: affected_names.into_iter().take(12).collect(),
            affected_child_count: 0,
            affected_rule_count: match &req.decision {
                ResolutionAction::AssignExisting {
                    remember_rule: Some(_),
                    ..
                } => 1,
                _ => 0,
            },
            affected_pin_count: 0,
            newly_matched_track_count,
            conflict_warnings,
        })
    }

    pub fn apply_resolution(&self, req: ResolutionRequest) -> Result<WorkspaceSnapshot, String> {
        if req.track_ids.is_empty() {
            return Err("Select at least one track to resolve.".to_owned());
        }
        let mut inner = self.lock()?;
        let selected: HashSet<&str> = req.track_ids.iter().map(String::as_str).collect();
        let eligible_count = inner
            .state
            .tracks
            .iter()
            .filter(|t| selected.contains(t.id.as_str()) && is_id3_standard_format(&t.format))
            .count();
        if eligible_count == 0 {
            return Err(
                "Selected tracks are in a non-ID3-standard format. Convert them to AIFF first."
                    .to_owned(),
            );
        }
        let before = inner.state.clone();
        let mut created_genre_ids = Vec::new();
        let label: String;

        let (target_genre_id, target_genre_name) = match req.decision {
            ResolutionAction::AddGenre { name, parent_id } => {
                if let Some(ref pid) = parent_id
                    && !inner.state.genres.iter().any(|g| g.id == *pid)
                {
                    return Err("Selected parent genre does not exist.".to_owned());
                }
                let cleaned = Self::validate_sibling_unique(
                    &inner.state.genres,
                    &name,
                    parent_id.as_deref(),
                    None,
                )?;
                let next_order = inner
                    .state
                    .genres
                    .iter()
                    .filter(|g| g.parent_id == parent_id)
                    .map(|g| g.sort_order + 1)
                    .max()
                    .unwrap_or(0);
                let new_id = Uuid::new_v4().to_string();
                created_genre_ids.push(new_id.clone());
                inner.state.genres.push(GenreNode {
                    id: new_id.clone(),
                    name: cleaned.clone(),
                    parent_id,
                    sort_order: next_order,
                });
                label = format!("Add \"{cleaned}\" and assign {eligible_count} track(s)");
                (new_id, cleaned)
            }
            ResolutionAction::AssignExisting {
                genre_id,
                remember_rule,
            } => {
                let target_name = inner
                    .state
                    .genres
                    .iter()
                    .find(|g| g.id == genre_id)
                    .map(|g| g.name.clone())
                    .ok_or_else(|| "Selected genre does not exist.".to_owned())?;

                if let Some(kind) = remember_rule {
                    let norm = normalize_label(&req.group_key);
                    if !norm.is_empty()
                        && !norm.starts_with("multi:")
                        && !norm.starts_with("conflict:")
                    {
                        let source_display = inner
                            .state
                            .tracks
                            .iter()
                            .filter(|t| selected.contains(t.id.as_str()))
                            .flat_map(|t| t.original_genres.iter())
                            .find(|raw| normalize_label(raw) == norm)
                            .cloned()
                            .unwrap_or_else(|| req.group_key.clone());

                        if let Some(existing_rule) = inner
                            .state
                            .rules
                            .iter_mut()
                            .find(|r| r.normalized_source == norm)
                        {
                            existing_rule.target_genre_id = genre_id.clone();
                            existing_rule.kind = kind;
                            existing_rule.source_value = source_display;
                        } else {
                            inner.state.rules.push(GenreRule {
                                id: Uuid::new_v4().to_string(),
                                source_value: source_display,
                                normalized_source: norm,
                                target_genre_id: genre_id.clone(),
                                kind,
                            });
                        }
                    }
                }
                label = format!("Assign {eligible_count} track(s) to \"{target_name}\"");
                (genre_id, target_name)
            }
        };

        for track in &mut inner.state.tracks {
            if selected.contains(track.id.as_str()) && is_id3_standard_format(&track.format) {
                let p = Path::new(&track.canonical_path);
                if track.availability == TrackAvailability::Available && p.exists() {
                    if let Err(err) =
                        write_genre_tags_to_file(p, std::slice::from_ref(&target_genre_name))
                    {
                        inner.state = before;
                        return Err(err);
                    }
                    track.original_genres = vec![target_genre_name.clone()];
                    track.source_tags_changed = false;
                }
                track.approved_genre_id = Some(target_genre_id.clone());
                track.swipe_deferred = false;
            }
        }

        Self::commit(&mut inner, Some(label), created_genre_ids, before)?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn create_rule(
        &self,
        source_value: &str,
        target_genre_id: &str,
        kind: RuleKind,
    ) -> Result<WorkspaceSnapshot, String> {
        let cleaned = clean_display_name(source_value);
        if cleaned.is_empty() {
            return Err("Rule source text cannot be blank.".to_owned());
        }
        let norm = normalize_label(&cleaned);
        let mut inner = self.lock()?;
        let target_name = inner
            .state
            .genres
            .iter()
            .find(|g| g.id == target_genre_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "Target genre does not exist.".to_owned())?;
        if inner
            .state
            .rules
            .iter()
            .any(|r| r.normalized_source == norm && r.target_genre_id == target_genre_id)
        {
            return Err(format!(
                "A rule mapping \"{cleaned}\" to \"{target_name}\" already exists."
            ));
        }

        let before = inner.state.clone();
        inner.state.rules.push(GenreRule {
            id: Uuid::new_v4().to_string(),
            source_value: cleaned.clone(),
            normalized_source: norm,
            target_genre_id: target_genre_id.to_owned(),
            kind,
        });
        Self::commit(
            &mut inner,
            Some(format!("Add mapping \"{cleaned}\" → \"{target_name}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn update_rule(
        &self,
        rule_id: &str,
        source_value: &str,
        target_genre_id: &str,
        kind: RuleKind,
    ) -> Result<WorkspaceSnapshot, String> {
        let cleaned = clean_display_name(source_value);
        if cleaned.is_empty() {
            return Err("Rule source text cannot be blank.".to_owned());
        }
        let norm = normalize_label(&cleaned);
        let mut inner = self.lock()?;
        if !inner.state.genres.iter().any(|g| g.id == target_genre_id) {
            return Err("Target genre does not exist.".to_owned());
        }
        if !inner.state.rules.iter().any(|r| r.id == rule_id) {
            return Err("Rule not found.".to_owned());
        }
        let before = inner.state.clone();
        if let Some(rule) = inner.state.rules.iter_mut().find(|r| r.id == rule_id) {
            rule.source_value = cleaned.clone();
            rule.normalized_source = norm;
            rule.target_genre_id = target_genre_id.to_owned();
            rule.kind = kind;
        }
        Self::commit(
            &mut inner,
            Some(format!("Update mapping \"{cleaned}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

    pub fn delete_rule(&self, rule_id: &str) -> Result<WorkspaceSnapshot, String> {
        let mut inner = self.lock()?;
        let source_value = inner
            .state
            .rules
            .iter()
            .find(|r| r.id == rule_id)
            .map(|r| r.source_value.clone())
            .ok_or_else(|| "Rule not found.".to_owned())?;
        let before = inner.state.clone();
        inner.state.rules.retain(|r| r.id != rule_id);
        Self::commit(
            &mut inner,
            Some(format!("Remove mapping \"{source_value}\"")),
            Vec::new(),
            before,
        )?;
        Ok(Self::build_snapshot(&inner))
    }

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
        target_format: super::convert::ConversionTargetFormat,
    ) -> Result<super::convert::ConversionPreview, String> {
        let inner = self.lock()?;
        Ok(super::convert::build_conversion_preview(
            track_ids,
            target_format,
            &inner.state.tracks,
        ))
    }

    pub fn convert_tracks_in_place(
        &self,
        track_ids: &[String],
        target_format: super::convert::ConversionTargetFormat,
        cancel_flag: &std::sync::atomic::AtomicBool,
    ) -> Result<(super::convert::ConversionReport, WorkspaceSnapshot), String> {
        let tracks = {
            let inner = self.lock()?;
            inner.state.tracks.clone()
        };

        let (report, updates) = super::convert::execute_in_place_conversion(
            track_ids,
            target_format,
            &tracks,
            cancel_flag,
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
    ) -> Result<Vec<super::players::TrackCompatibilityReport>, String> {
        let profile = super::players::built_in_profiles()
            .into_iter()
            .find(|p| p.id == player_id)
            .ok_or_else(|| format!("Unknown player profile: {player_id}"))?;
        let inner = self.lock()?;
        let mut reports = Vec::with_capacity(inner.state.tracks.len());
        for track in &inner.state.tracks {
            reports.push(super::players::evaluate_track_with_profile(
                track, &profile,
            )?);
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
        let valid_player = super::players::built_in_profiles()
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

    pub fn get_tracks_by_ids(&self, track_ids: &[String]) -> Result<Vec<TrackRecord>, String> {
        let inner = self.lock()?;
        let id_set: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
        Ok(inner
            .state
            .tracks
            .iter()
            .filter(|t| id_set.contains(t.id.as_str()))
            .cloned()
            .collect())
    }

    pub fn batch_apply_musicbrainz(
        &self,
        entries: Vec<super::musicbrainz::BatchApplyCandidate>,
    ) -> Result<WorkspaceSnapshot, String> {
        if entries.is_empty() {
            return Err("No candidates selected to apply.".to_owned());
        }
        let mut inner = self.lock()?;
        let before = inner.state.clone();
        let mut applied_count = 0usize;

        for entry in entries {
            let Some(track) = inner
                .state
                .tracks
                .iter_mut()
                .find(|t| t.id == entry.track_id)
            else {
                continue;
            };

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

    pub fn undo(&self) -> Result<UndoResult, String> {
        let mut inner = self.lock()?;
        let entry = inner
            .undo_stack
            .pop()
            .ok_or_else(|| "Nothing to undo.".to_owned())?;

        let mut next_state = entry.snapshot.clone();
        let mut preserved_genre_names = Vec::new();

        // Do not silently delete a newly created genre if a later action depends on it.
        for created_id in &entry.created_genre_ids {
            let referenced = next_state
                .tracks
                .iter()
                .any(|t| t.approved_genre_id.as_deref() == Some(created_id.as_str()))
                || next_state
                    .genres
                    .iter()
                    .any(|g| g.parent_id.as_deref() == Some(created_id.as_str()))
                || next_state
                    .rules
                    .iter()
                    .any(|r| r.target_genre_id == *created_id)
                || next_state.pinned_genre_ids.contains(created_id);

            if referenced
                && let Some(existing) = inner.state.genres.iter().find(|g| g.id == *created_id)
            {
                preserved_genre_names.push(existing.name.clone());
                next_state.genres.push(existing.clone());
            }
        }

        // Restore embedded genre tags on standard files whose genre tags changed.
        let current_by_id: HashMap<&str, &TrackRecord> = inner
            .state
            .tracks
            .iter()
            .map(|t| (t.id.as_str(), t))
            .collect();
        for restored_track in &next_state.tracks {
            if let Some(current_track) = current_by_id.get(restored_track.id.as_str())
                && current_track.original_genres != restored_track.original_genres
                && is_id3_standard_format(&restored_track.format)
                && restored_track.availability == TrackAvailability::Available
            {
                let p = Path::new(&restored_track.canonical_path);
                if p.exists() {
                    let _ = write_genre_tags_to_file(p, &restored_track.original_genres);
                }
            }
        }

        if let Err(err) = Self::persist_state(&inner.state_path, &next_state) {
            inner.undo_stack.push(entry);
            return Err(err);
        }

        inner.state = next_state;
        let snapshot = Self::build_snapshot(&inner);
        Ok(UndoResult {
            undone_label: entry.label,
            preserved_genre_names,
            snapshot,
        })
    }
}
