use std::sync::Arc;

use tauri::State;

use crate::domain::model::{RekordboxSettings, WorkspaceSnapshot};
use crate::domain::rekordbox::{
    RekordboxExportReport, RekordboxPullEntry, RekordboxPullReport, RekordboxScanReport,
};
use crate::domain::store::LibraryStore;

#[tauri::command]
pub async fn update_rekordbox_settings(
    settings: RekordboxSettings,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.update_rekordbox_settings(settings))
        .await
        .map_err(|e| format!("Update Rekordbox settings task failed: {e}"))?
}

#[tauri::command]
pub async fn scan_rekordbox_diff(
    store: State<'_, Arc<LibraryStore>>,
) -> Result<RekordboxScanReport, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.scan_rekordbox())
        .await
        .map_err(|e| format!("Rekordbox scan task failed: {e}"))?
}

#[tauri::command]
pub async fn apply_rekordbox_pull(
    entries: Vec<RekordboxPullEntry>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(RekordboxPullReport, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.apply_rekordbox_pull(entries))
        .await
        .map_err(|e| format!("Rekordbox pull task failed: {e}"))?
}

#[tauri::command]
pub async fn export_rekordbox_xml(
    output_path: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<RekordboxExportReport, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.export_rekordbox(output_path))
        .await
        .map_err(|e| format!("Rekordbox export task failed: {e}"))?
}
