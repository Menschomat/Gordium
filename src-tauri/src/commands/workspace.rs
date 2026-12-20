use tauri::State;

use crate::domain::model::{
    ImpactPreview, ImportSummary, RescanSummary, UndoResult, WorkspaceSnapshot,
};
use crate::domain::store::LibraryStore;

#[tauri::command]
pub fn get_workspace_snapshot(store: State<'_, LibraryStore>) -> Result<WorkspaceSnapshot, String> {
    store.get_snapshot()
}

#[tauri::command]
pub fn import_folder(
    path: String,
    store: State<'_, LibraryStore>,
) -> Result<(ImportSummary, WorkspaceSnapshot), String> {
    store.import_root(&path)
}

#[tauri::command]
pub fn preview_remove_root(
    root_id: String,
    store: State<'_, LibraryStore>,
) -> Result<ImpactPreview, String> {
    store.preview_remove_root(&root_id)
}

#[tauri::command]
pub fn remove_root(
    root_id: String,
    store: State<'_, LibraryStore>,
) -> Result<WorkspaceSnapshot, String> {
    store.remove_root(&root_id)
}

#[tauri::command]
pub fn rescan_library(
    store: State<'_, LibraryStore>,
) -> Result<(RescanSummary, WorkspaceSnapshot), String> {
    store.rescan_all()
}

#[tauri::command]
pub fn retry_track_availability(
    track_id: String,
    store: State<'_, LibraryStore>,
) -> Result<WorkspaceSnapshot, String> {
    store.retry_track_availability(&track_id)
}

#[tauri::command]
pub fn undo_last_action(store: State<'_, LibraryStore>) -> Result<UndoResult, String> {
    store.undo()
}
