use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::State;

use crate::domain::export::{ExportJobReport, ExportJobRequest, ExportPreview, ExportRecord};
use crate::domain::store::LibraryStore;

pub struct ExportCancelFlag(pub Arc<AtomicBool>);

#[tauri::command]
pub fn preview_export(
    request: ExportJobRequest,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ExportPreview, String> {
    store.preview_export(&request)
}

#[tauri::command]
pub async fn run_export(
    request: ExportJobRequest,
    store: State<'_, Arc<LibraryStore>>,
    cancel: State<'_, ExportCancelFlag>,
) -> Result<ExportJobReport, String> {
    let store = Arc::clone(store.inner());
    let flag = Arc::clone(&cancel.0);
    tauri::async_runtime::spawn_blocking(move || store.run_export(&request, &flag))
        .await
        .map_err(|e| format!("Export task failed: {e}"))?
}

#[tauri::command]
pub fn cancel_export(cancel: State<'_, ExportCancelFlag>) {
    cancel.0.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn get_export_history(
    store: State<'_, Arc<LibraryStore>>,
) -> Result<Vec<ExportRecord>, String> {
    store.get_export_history()
}
