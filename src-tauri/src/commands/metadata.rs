use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::State;

use crate::domain::model::{
    ParsedMetadataSuggestion, SourceLinkKind, TrackMetadataUpdate, WorkspaceSnapshot,
};
use crate::domain::musicbrainz::{
    BatchApplyCandidate, BatchLookupReport, MusicBrainzCandidate, lookup_musicbrainz,
    lookup_musicbrainz_batch,
};
use crate::domain::store::LibraryStore;

pub struct MbCancelFlag(pub Arc<AtomicBool>);

#[tauri::command]
pub fn suggest_track_metadata(
    track_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ParsedMetadataSuggestion, String> {
    store.suggest_track_metadata(&track_id)
}

#[tauri::command]
pub fn update_track_metadata(
    track_id: String,
    update: TrackMetadataUpdate,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.update_track_metadata(&track_id, update)
}

#[tauri::command]
pub fn add_track_source_link(
    track_id: String,
    provider: String,
    url: String,
    kind: SourceLinkKind,
    label: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.add_track_source_link(&track_id, &provider, &url, kind, label)
}

#[tauri::command]
pub fn remove_track_source_link(
    track_id: String,
    link_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.remove_track_source_link(&track_id, &link_id)
}

#[tauri::command]
pub async fn lookup_musicbrainz_track(
    query: String,
    local_artist: Option<String>,
    local_title: Option<String>,
    local_mix: Option<String>,
    local_duration_secs: Option<f64>,
) -> Result<Vec<MusicBrainzCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        lookup_musicbrainz(
            &query,
            local_artist.as_deref(),
            local_title.as_deref(),
            local_mix.as_deref(),
            local_duration_secs,
        )
    })
    .await
    .map_err(|e| format!("MusicBrainz lookup task failed: {e}"))?
}

#[tauri::command]
pub async fn batch_lookup_musicbrainz(
    track_ids: Vec<String>,
    store: State<'_, Arc<LibraryStore>>,
    cancel: State<'_, MbCancelFlag>,
) -> Result<BatchLookupReport, String> {
    let tracks = store.get_tracks_by_ids(&track_ids)?;
    let flag = Arc::clone(&cancel.0);
    tauri::async_runtime::spawn_blocking(move || lookup_musicbrainz_batch(&tracks, &flag))
        .await
        .map_err(|e| format!("Batch MusicBrainz lookup failed: {e}"))
}

#[tauri::command]
pub fn cancel_musicbrainz_lookup(cancel: State<'_, MbCancelFlag>) {
    cancel.0.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn batch_apply_musicbrainz(
    entries: Vec<BatchApplyCandidate>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.batch_apply_musicbrainz(entries)
}
