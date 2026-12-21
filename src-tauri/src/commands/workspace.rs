use std::sync::Arc;

use tauri::{AppHandle, State};

use super::progress::tauri_progress_reporter;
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
    app: AppHandle,
    path: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(ImportSummary, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "import", "Importing folder", false);
    tauri::async_runtime::spawn_blocking(move || store.import_root_with_progress(&path, &progress))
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
    app: AppHandle,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(RescanSummary, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "rescan", "Rescanning library", false);
    tauri::async_runtime::spawn_blocking(move || store.rescan_all_with_progress(&progress))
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
