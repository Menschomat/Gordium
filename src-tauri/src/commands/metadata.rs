use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, State};

use super::progress::tauri_progress_reporter;
use crate::domain::model::{
    ParsedMetadataSuggestion, SourceLinkKind, TrackMetadataUpdate, WorkspaceSnapshot,
};
use crate::domain::musicbrainz::{
    BatchApplyCandidate, BatchLookupReport, MusicBrainzCandidate, lookup_musicbrainz,
    lookup_musicbrainz_batch_with_progress,
};
use crate::domain::store::LibraryStore;

pub struct MbCancelFlag(pub Arc<AtomicBool>);

#[tauri::command]
pub fn suggest_track_metadata(
    track_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ParsedMetadataSuggestion, String> {
    store.suggest_track_metadata(&track_id)
}

#[tauri::command]
pub async fn update_track_metadata(
    track_id: String,
    update: TrackMetadataUpdate,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.update_track_metadata(&track_id, update))
        .await
        .map_err(|e| format!("Update track metadata task failed: {e}"))?
}

#[tauri::command]
pub async fn add_track_source_link(
    track_id: String,
    provider: String,
    url: String,
    kind: SourceLinkKind,
    label: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        store.add_track_source_link(&track_id, &provider, &url, kind, label)
    })
    .await
    .map_err(|e| format!("Add source link task failed: {e}"))?
}

#[tauri::command]
pub async fn remove_track_source_link(
    track_id: String,
    link_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        store.remove_track_source_link(&track_id, &link_id)
    })
    .await
    .map_err(|e| format!("Remove source link task failed: {e}"))?
}

#[tauri::command]
pub async fn lookup_musicbrainz_track(
    query: String,
    local_artist: Option<String>,
    local_title: Option<String>,
    local_mix: Option<String>,
    local_duration_secs: Option<f64>,
) -> Result<Vec<MusicBrainzCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        lookup_musicbrainz(
            &query,
            local_artist.as_deref(),
            local_title.as_deref(),
            local_mix.as_deref(),
            local_duration_secs,
        )
    })
    .await
    .map_err(|e| format!("MusicBrainz lookup task failed: {e}"))?
}

#[tauri::command]
pub async fn batch_lookup_musicbrainz(
    app: AppHandle,
    track_ids: Vec<String>,
    store: State<'_, Arc<LibraryStore>>,
    cancel: State<'_, MbCancelFlag>,
) -> Result<BatchLookupReport, String> {
    let tracks = store.get_tracks_by_ids(&track_ids)?;
    let flag = Arc::clone(&cancel.0);
    let progress =
        tauri_progress_reporter(app, "musicbrainz-batch", "Looking up MusicBrainz", true);
    tauri::async_runtime::spawn_blocking(move || {
        lookup_musicbrainz_batch_with_progress(&tracks, &flag, &progress)
    })
    .await
    .map_err(|e| format!("Batch MusicBrainz lookup failed: {e}"))
}

#[tauri::command]
pub fn cancel_musicbrainz_lookup(cancel: State<'_, MbCancelFlag>) {
    cancel.0.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub async fn batch_apply_musicbrainz(
    app: AppHandle,
    entries: Vec<BatchApplyCandidate>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    let progress =
        tauri_progress_reporter(app, "musicbrainz-apply", "Applying MusicBrainz tags", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.batch_apply_musicbrainz_with_progress(entries, &progress)
    })
    .await
    .map_err(|e| format!("Apply MusicBrainz matches task failed: {e}"))?
}

const ALLOWED_EXTERNAL_HOSTS: &[&str] = &[
    "soundcloud.com",
    "www.soundcloud.com",
    "musicbrainz.org",
    "www.musicbrainz.org",
    "beatport.com",
    "www.beatport.com",
];

fn validate_external_search_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("External URL is empty or too long.".to_owned());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("External URL contains invalid characters.".to_owned());
    }
    let rest = trimmed
        .strip_prefix("https://")
        .ok_or_else(|| "Only HTTPS URLs can be opened externally.".to_owned())?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..host_end];
    if authority.contains('@') || authority.contains(':') {
        return Err("External URL authority is not allowed.".to_owned());
    }
    let host = authority.to_ascii_lowercase();
    if !ALLOWED_EXTERNAL_HOSTS.contains(&host.as_str()) {
        return Err(format!("External host '{host}' is not allowlisted."));
    }
    Ok(trimmed.to_owned())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let safe_url = validate_external_search_url(&url)?;
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&safe_url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&safe_url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &safe_url])
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn sync_track_from_soundcloud(
    track_id: String,
    url: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let sync = crate::domain::soundcloud::fetch_soundcloud_oembed(&url)?;
        store.apply_soundcloud_sync(&track_id, sync)
    })
    .await
    .map_err(|e| format!("SoundCloud sync task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::validate_external_search_url;

    #[test]
    fn validates_only_allowlisted_https_search_urls() {
        assert!(validate_external_search_url("https://soundcloud.com/search?q=test").is_ok());
        assert!(
            validate_external_search_url(
                "https://musicbrainz.org/search?type=recording&query=test"
            )
            .is_ok()
        );
        assert!(validate_external_search_url("https://www.beatport.com/search?q=test").is_ok());

        assert!(validate_external_search_url("http://soundcloud.com/search?q=test").is_err());
        assert!(validate_external_search_url("file:///etc/passwd").is_err());
        assert!(validate_external_search_url("https://evil.example/search?q=test").is_err());
        assert!(validate_external_search_url("https://soundcloud.com@evil.example/").is_err());
    }
}
