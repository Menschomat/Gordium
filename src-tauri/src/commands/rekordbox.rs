use std::sync::Arc;

use tauri::{AppHandle, State};

use super::progress::tauri_progress_reporter;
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
    app: AppHandle,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<RekordboxScanReport, String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "rekordbox-scan", "Scanning Rekordbox XML", false);
    tauri::async_runtime::spawn_blocking(move || store.scan_rekordbox_with_progress(&progress))
        .await
        .map_err(|e| format!("Rekordbox scan task failed: {e}"))?
}

#[tauri::command]
pub async fn apply_rekordbox_pull(
    app: AppHandle,
    entries: Vec<RekordboxPullEntry>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(RekordboxPullReport, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "rekordbox-pull", "Applying Rekordbox tags", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.apply_rekordbox_pull_with_progress(entries, &progress)
    })
    .await
    .map_err(|e| format!("Rekordbox pull task failed: {e}"))?
}

#[tauri::command]
pub async fn export_rekordbox_xml(
    app: AppHandle,
    output_path: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<RekordboxExportReport, String> {
    let store = Arc::clone(store.inner());
    let progress =
        tauri_progress_reporter(app, "rekordbox-export", "Exporting Rekordbox XML", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.export_rekordbox_with_progress(output_path, &progress)
    })
    .await
    .map_err(|e| format!("Rekordbox export task failed: {e}"))?
}
