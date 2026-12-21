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
    pub(super) fn commit(
        inner: &mut StoreInner,
        undo_label: Option<String>,
        created_genre_ids: Vec<String>,
        before: LibraryState,
    ) -> Result<(), String> {
        if let Err(err) = inner.db.sync_state(&before, &inner.state) {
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
