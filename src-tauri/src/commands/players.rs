use std::sync::Arc;

use tauri::State;

use crate::domain::model::{PlaybackReportStatus, WorkspaceSnapshot};
use crate::domain::players::{PlayerProfile, TrackCompatibilityReport, built_in_profiles};
use crate::domain::store::LibraryStore;

#[tauri::command]
pub fn get_player_profiles() -> Vec<PlayerProfile> {
    built_in_profiles()
}

#[tauri::command]
pub fn evaluate_player_compatibility(
    player_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<Vec<TrackCompatibilityReport>, String> {
    store.evaluate_player_compatibility(&player_id)
}

#[tauri::command]
pub async fn record_playback_report(
    track_id: String,
    player_id: String,
    status: PlaybackReportStatus,
    firmware: Option<String>,
    date: String,
    notes: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        store.record_playback_report(&track_id, &player_id, status, firmware, &date, notes)
    })
    .await
    .map_err(|e| format!("Record playback report task failed: {e}"))?
}
