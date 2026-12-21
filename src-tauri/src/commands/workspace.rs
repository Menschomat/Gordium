use std::sync::Arc;

use tauri::State;

use crate::domain::model::{
    ImpactPreview, ImportSummary, RescanSummary, UndoResult, WorkspaceSnapshot,
};
use crate::domain::store::LibraryStore;

#[tauri::command]
pub fn get_workspace_snapshot(
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.get_snapshot()
}

#[tauri::command]
pub async fn import_folder(
    path: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(ImportSummary, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.import_root(&path))
        .await
        .map_err(|e| format!("Import task failed: {e}"))?
}

#[tauri::command]
pub fn preview_remove_root(
    root_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ImpactPreview, String> {
    store.preview_remove_root(&root_id)
}

#[tauri::command]
pub async fn remove_root(
    root_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.remove_root(&root_id))
        .await
        .map_err(|e| format!("Remove folder task failed: {e}"))?
}

#[tauri::command]
pub async fn rescan_library(
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(RescanSummary, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.rescan_all())
        .await
        .map_err(|e| format!("Rescan task failed: {e}"))?
}

#[tauri::command]
pub async fn retry_track_availability(
    track_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.retry_track_availability(&track_id))
        .await
        .map_err(|e| format!("Retry task failed: {e}"))?
}

#[tauri::command]
pub async fn undo_last_action(store: State<'_, Arc<LibraryStore>>) -> Result<UndoResult, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.undo())
        .await
        .map_err(|e| format!("Undo task failed: {e}"))?
}
