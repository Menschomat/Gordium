use std::sync::Arc;

use tauri::State;

use crate::domain::model::WaveformData;
use crate::domain::store::LibraryStore;
use crate::domain::stream_server::AudioStreamServer;

#[tauri::command]
pub async fn get_track_waveform(
    track_id: String,
    buckets: Option<usize>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WaveformData, String> {
    let store = Arc::clone(store.inner());
    let bucket_count = buckets.unwrap_or(120);
    tauri::async_runtime::spawn_blocking(move || store.get_track_waveform(&track_id, bucket_count))
        .await
        .map_err(|e| format!("Waveform task failed: {e}"))?
}

#[tauri::command]
pub fn get_audio_stream_url(
    track_id: String,
    store: State<'_, Arc<LibraryStore>>,
    server: State<'_, AudioStreamServer>,
) -> Result<String, String> {
    let _ = store.get_track_path(&track_id)?;
    Ok(server.url_for_track(&track_id))
}

#[tauri::command]
pub fn get_artwork_base_url(server: State<'_, AudioStreamServer>) -> String {
    server.artwork_base_url()
}
