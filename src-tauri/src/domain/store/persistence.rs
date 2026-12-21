use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use super::super::model::LibraryState;
use super::{LibraryStore, MAX_UNDO_HISTORY, StoreInner, UndoEntry};

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl LibraryStore {
    pub(super) fn persist_state(path: &Path, state: &LibraryState) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create app data directory: {e}"))?;
        }
        let serialized = serde_json::to_string_pretty(state)
            .map_err(|e| format!("Failed to serialize library state: {e}"))?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, serialized)
            .map_err(|e| format!("Failed to write temporary state file: {e}"))?;
        fs::rename(&tmp_path, path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Failed to commit state file: {e}")
        })?;
        Ok(())
    }

    pub(super) fn commit(
        inner: &mut StoreInner,
        undo_label: Option<String>,
        created_genre_ids: Vec<String>,
        before: LibraryState,
    ) -> Result<(), String> {
        if let Err(err) = Self::persist_state(&inner.state_path, &inner.state) {
            inner.state = before;
            return Err(err);
        }
        if let Some(label) = undo_label {
            inner.undo_stack.push(UndoEntry {
                label,
                snapshot: before,
                created_genre_ids,
            });
            if inner.undo_stack.len() > MAX_UNDO_HISTORY {
                inner.undo_stack.remove(0);
            }
        }
        Ok(())
    }
}
