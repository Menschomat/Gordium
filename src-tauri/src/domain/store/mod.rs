mod genres;
mod import;
mod persistence;
mod rekordbox;
mod tracks;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::audio::{extract_waveform, is_id3_standard_format, write_genre_tags_to_file};
use super::duplicates::analyze_duplicates;
use super::model::{
    DuplicateGroupView, LibraryState, SCHEMA_VERSION, TrackAvailability, TrackRecord, UndoResult,
    WaveformData, WorkspaceSnapshot,
};
use super::resolution::compute_workspace_views;

pub(super) const MAX_UNDO_HISTORY: usize = 50;
const MAX_WAVEFORM_CACHE_ENTRIES: usize = 256;

pub(super) struct UndoEntry {
    pub(super) label: String,
    pub(super) created_genre_ids: Vec<String>,
    pub(super) snapshot: LibraryState,
}

pub(super) struct StoreInner {
    pub(super) state_path: PathBuf,
    pub(super) state: LibraryState,
    pub(super) undo_stack: Vec<UndoEntry>,
    pub(super) duplicate_groups: Vec<DuplicateGroupView>,
}

pub struct LibraryStore {
    pub(super) inner: Mutex<StoreInner>,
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
            let mut migrated_legacy_artwork = false;
            for track in &mut loaded.tracks {
                if let Some(legacy) = track.legacy_artwork_data_url.take()
                    && !legacy.is_empty()
                {
                    track.has_artwork = true;
                    migrated_legacy_artwork = true;
                }
            }
            if migrated_legacy_artwork {
                // Immediately shrink legacy JSON state on disk after dropping inline base64 covers.
                let _ = Self::persist_state(&state_path, &loaded);
            }
            loaded
        } else {
            LibraryState::default()
        };

        let duplicate_groups = analyze_duplicates(&state.tracks);

        Ok(Self {
            inner: Mutex::new(StoreInner {
                state,
                undo_stack: Vec::new(),
                state_path,
                duplicate_groups,
            }),
            waveform_cache: Mutex::new(HashMap::new()),
        })
    }

    pub(super) fn refresh_duplicates(inner: &mut StoreInner) {
        inner.duplicate_groups = analyze_duplicates(&inner.state.tracks);
    }

    fn build_snapshot(inner: &StoreInner) -> WorkspaceSnapshot {
        let (tracks, genres, review_groups, mut counts) =
            compute_workspace_views(&inner.state.tracks, &inner.state.genres, &inner.state.rules);
        let duplicate_track_ids: HashSet<&str> = inner
            .duplicate_groups
            .iter()
            .flat_map(|g| g.track_ids.iter().map(String::as_str))
            .collect();
        counts.duplicates = duplicate_track_ids.len();
        WorkspaceSnapshot {
            roots: inner.state.roots.clone(),
            tracks,
            genres,
            rules: inner.state.rules.clone(),
            review_groups,
            duplicate_groups: inner.duplicate_groups.clone(),
            pinned_genre_ids: inner.state.pinned_genre_ids.clone(),
            rekordbox: inner.state.rekordbox.clone(),
            counts,
            undo_label: inner.undo_stack.last().map(|u| u.label.clone()),
            undo_count: inner.undo_stack.len(),
        }
    }

    pub(super) fn lock(&self) -> Result<std::sync::MutexGuard<'_, StoreInner>, String> {
        self.inner
            .lock()
            .map_err(|_| "Internal library state lock error".to_owned())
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
        Self::refresh_duplicates(&mut inner);
        let snapshot = Self::build_snapshot(&inner);
        Ok(UndoResult {
            undone_label: entry.label,
            preserved_genre_names,
            snapshot,
        })
    }
}
