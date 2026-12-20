use tauri::State;

use crate::domain::model::WaveformData;
use crate::domain::store::LibraryStore;

#[tauri::command]
pub fn get_track_waveform(
    track_id: String,
    buckets: Option<usize>,
    store: State<'_, LibraryStore>,
) -> Result<WaveformData, String> {
    store.get_track_waveform(&track_id, buckets.unwrap_or(120))
}
