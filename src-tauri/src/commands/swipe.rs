use std::sync::Arc;

use tauri::State;

use crate::domain::model::WorkspaceSnapshot;
use crate::domain::store::LibraryStore;

#[tauri::command]
pub async fn assign_track_genre(
    track_id: String,
    genre_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.assign_track_genre(&track_id, &genre_id))
        .await
        .map_err(|e| format!("Assign track genre task failed: {e}"))?
}

#[tauri::command]
pub async fn defer_track(
    track_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.defer_track(&track_id))
        .await
        .map_err(|e| format!("Defer track task failed: {e}"))?
}

#[tauri::command]
pub async fn trash_track(
    track_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(String, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.trash_track(&track_id))
        .await
        .map_err(|e| format!("Move to Trash task failed: {e}"))?
}

#[tauri::command]
pub async fn set_pinned_genres(
    genre_ids: Vec<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.set_pinned_genres(genre_ids))
        .await
        .map_err(|e| format!("Set pinned genres task failed: {e}"))?
}
