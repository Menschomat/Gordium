use std::sync::Arc;

use tauri::State;

use crate::domain::model::{
    GenreNode, ImpactPreview, ResolutionRequest, RuleKind, WorkspaceSnapshot,
};
use crate::domain::store::LibraryStore;

#[tauri::command]
pub fn seed_example_genres(
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.seed_example_genres()
}

#[tauri::command]
pub fn create_genre(
    name: String,
    parent_id: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<(GenreNode, WorkspaceSnapshot), String> {
    store.create_genre(&name, parent_id)
}

#[tauri::command]
pub fn rename_genre(
    genre_id: String,
    new_name: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.rename_genre(&genre_id, &new_name)
}

#[tauri::command]
pub fn move_genre(
    genre_id: String,
    new_parent_id: Option<String>,
    new_index: Option<usize>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.move_genre(&genre_id, new_parent_id, new_index)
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
pub fn merge_genre(
    source_id: String,
    target_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.merge_genre(&source_id, &target_id)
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
pub fn delete_genre(
    genre_id: String,
    reassign_to: Option<String>,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.delete_genre(&genre_id, reassign_to)
}

#[tauri::command]
pub fn preview_resolution(
    request: ResolutionRequest,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<ImpactPreview, String> {
    store.preview_resolution(&request)
}

#[tauri::command]
pub fn apply_resolution(
    request: ResolutionRequest,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.apply_resolution(request)
}

#[tauri::command]
pub fn create_rule(
    source_value: String,
    target_genre_id: String,
    kind: RuleKind,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.create_rule(&source_value, &target_genre_id, kind)
}

#[tauri::command]
pub fn update_rule(
    rule_id: String,
    source_value: String,
    target_genre_id: String,
    kind: RuleKind,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.update_rule(&rule_id, &source_value, &target_genre_id, kind)
}

#[tauri::command]
pub fn delete_rule(
    rule_id: String,
    store: State<'_, Arc<LibraryStore>>,
) -> Result<WorkspaceSnapshot, String> {
    store.delete_rule(&rule_id)
}
