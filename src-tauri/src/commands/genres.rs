use std::sync::Arc;

use tauri::{AppHandle, State};

use super::progress::tauri_progress_reporter;
use crate::domain::model::{
    GenreNode, ImpactPreview, ResolutionRequest, RuleKind, WorkspaceSnapshot,
};
use crate::domain::store::LibraryStore;

#[tauri::command]
pub async fn seed_example_genres(
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.seed_example_genres())
        .await
        .map_err(|e| format!("Seed genres task failed: {e}"))?
}

#[tauri::command]
pub async fn create_genre(
    name: String,
    parent_id: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(GenreNode, WorkspaceSnapshot), String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.create_genre(&name, parent_id))
        .await
        .map_err(|e| format!("Create genre task failed: {e}"))?
}

#[tauri::command]
pub async fn rename_genre(
    app: AppHandle,
    genre_id: String,
    new_name: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "genre-update", "Updating genre tags", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.rename_genre_with_progress(&genre_id, &new_name, &progress)
    })
    .await
    .map_err(|e| format!("Rename genre task failed: {e}"))?
}

#[tauri::command]
pub async fn move_genre(
    genre_id: String,
    new_parent_id: Option<String>,
    new_index: Option<usize>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        store.move_genre(&genre_id, new_parent_id, new_index)
    })
    .await
    .map_err(|e| format!("Move genre task failed: {e}"))?
}

#[tauri::command]
pub fn preview_merge_genre(
    source_id: String,
    target_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ImpactPreview, String> {
    store.preview_merge_genre(&source_id, &target_id)
}

#[tauri::command]
pub async fn merge_genre(
    app: AppHandle,
    source_id: String,
    target_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "genre-update", "Updating genre tags", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.merge_genre_with_progress(&source_id, &target_id, &progress)
    })
    .await
    .map_err(|e| format!("Merge genre task failed: {e}"))?
}

#[tauri::command]
pub fn preview_delete_genre(
    genre_id: String,
    reassign_to: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ImpactPreview, String> {
    store.preview_delete_genre(&genre_id, reassign_to)
}

#[tauri::command]
pub async fn delete_genre(
    app: AppHandle,
    genre_id: String,
    reassign_to: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "genre-update", "Updating genre tags", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.delete_genre_with_progress(&genre_id, reassign_to, &progress)
    })
    .await
    .map_err(|e| format!("Delete genre task failed: {e}"))?
}

#[tauri::command]
pub fn preview_resolution(
    request: ResolutionRequest,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ImpactPreview, String> {
    store.preview_resolution(&request)
}

#[tauri::command]
pub async fn apply_resolution(
    app: AppHandle,
    request: ResolutionRequest,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    let progress = tauri_progress_reporter(app, "genre-update", "Updating genre tags", false);
    tauri::async_runtime::spawn_blocking(move || {
        store.apply_resolution_with_progress(request, &progress)
    })
    .await
    .map_err(|e| format!("Apply resolution task failed: {e}"))?
}

#[tauri::command]
pub async fn create_rule(
    source_value: String,
    target_genre_id: String,
    kind: RuleKind,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        store.create_rule(&source_value, &target_genre_id, kind)
    })
    .await
    .map_err(|e| format!("Create rule task failed: {e}"))?
}

#[tauri::command]
pub async fn update_rule(
    rule_id: String,
    source_value: String,
    target_genre_id: String,
    kind: RuleKind,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || {
        store.update_rule(&rule_id, &source_value, &target_genre_id, kind)
    })
    .await
    .map_err(|e| format!("Update rule task failed: {e}"))?
}

#[tauri::command]
pub async fn delete_rule(
    rule_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    let store = Arc::clone(store.inner());
    tauri::async_runtime::spawn_blocking(move || store.delete_rule(&rule_id))
        .await
        .map_err(|e| format!("Delete rule task failed: {e}"))?
}
