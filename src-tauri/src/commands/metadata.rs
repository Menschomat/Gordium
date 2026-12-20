use std::sync::Arc;

use tauri::State;

use crate::domain::model::{
    ParsedMetadataSuggestion, SourceLinkKind, TrackMetadataUpdate, WorkspaceSnapshot,
};
use crate::domain::store::LibraryStore;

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
