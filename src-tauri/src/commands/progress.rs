use std::sync::Arc;

use tauri::{AppHandle, Emitter};

use crate::domain::progress::ProgressReporter;

pub const TASK_PROGRESS_EVENT: &str = "gordium://task-progress";

pub fn tauri_progress_reporter(
    app: AppHandle,
    task_id: impl Into<String>,
    title: impl Into<String>,
    cancellable: bool,
) -> ProgressReporter {
    ProgressReporter::new(
        task_id,
        title,
        cancellable,
        Arc::new(move |event| {
            let _ = app.emit(TASK_PROGRESS_EVENT, event);
        }),
    )
}
