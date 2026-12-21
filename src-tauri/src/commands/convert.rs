use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::State;

use crate::domain::convert::{ConversionPreview, ConversionReport, ConversionTargetFormat};
use crate::domain::model::WorkspaceSnapshot;
use crate::domain::store::LibraryStore;

pub struct ConvertCancelFlag(pub Arc<AtomicBool>);

#[tauri::command]
pub async fn preview_convert_tracks(
    track_ids: Vec<String>,
    target_format: ConversionTargetFormat,
    for_player_id: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ConversionPreview, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        store.preview_convert_tracks(&track_ids, target_format, for_player_id.as_deref())
    })
    .await
    .map_err(|e| format!("Preview conversion task failed: {e}"))?
}

#[tauri::command]
pub async fn convert_tracks_in_place(
    track_ids: Vec<String>,
    target_format: ConversionTargetFormat,
    for_player_id: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
    cancel: State<'_, ConvertCancelFlag>,
) -> Result<(ConversionReport, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    let flag = Arc::clone(&cancel.0);
    tauri::async_runtime::spawn_blocking(move || {
        store.convert_tracks_in_place(&track_ids, target_format, for_player_id.as_deref(), &flag)
    })
    .await
    .map_err(|e| format!("Conversion task failed: {e}"))?
}

#[tauri::command]
pub fn cancel_conversion(cancel: State<'_, ConvertCancelFlag>) {
    cancel.0.store(true, Ordering::Relaxed);
}
