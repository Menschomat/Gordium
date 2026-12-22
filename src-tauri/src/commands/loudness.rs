use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, State};

use super::progress::tauri_progress_reporter;
use crate::domain::model::{LoudnessSettings, WorkspaceSnapshot};
use crate::domain::store::LibraryStore;
use crate::domain::store::loudness::{LoudnessAnalysisReport, ReplayGainApplyReport};

pub struct LoudnessCancelFlag(pub Arc<AtomicBool>);

#[tauri::command]
pub fn update_loudness_settings(
    settings: LoudnessSettings,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.update_loudness_settings(settings)
}

#[tauri::command]
pub async fn analyze_track_loudness(
    app: AppHandle,
    track_ids: Vec<String>,
    store: State<'_, Arc<LibraryStore>>,
    cancel: State<'_, LoudnessCancelFlag>,
) -> Result<(LoudnessAnalysisReport, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    let flag = Arc::clone(&cancel.0);
    let progress = tauri_progress_reporter(app, "loudness-analyze", "Analyzing loudness", true);
    tauri::async_runtime::spawn_blocking(move || {
        store.analyze_tracks_loudness_with_progress(&track_ids, &flag, &progress)
    })
    .await
    .map_err(|e| format!("Loudness analysis task failed: {e}"))?
}

#[tauri::command]
pub fn cancel_loudness_analysis(cancel: State<'_, LoudnessCancelFlag>) {
    cancel.0.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub async fn apply_replaygain_tags(
    app: AppHandle,
    track_ids: Vec<String>,
    target_lufs: f64,
    prevent_clipping: bool,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(ReplayGainApplyReport, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    let progress =
        tauri_progress_reporter(app, "replaygain-apply", "Writing ReplayGain tags", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.apply_replaygain_with_progress(&track_ids, target_lufs, prevent_clipping, &progress)
    })
    .await
    .map_err(|e| format!("ReplayGain tagging task failed: {e}"))?
}
