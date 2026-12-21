use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

/// Minimum interval between intermediate progress events so rapid loops
/// do not flood the IPC channel. Start, final, and finish events bypass throttling.
const THROTTLE_INTERVAL: Duration = Duration::from_millis(40);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskProgressEvent {
    pub task_id: String,
    pub title: String,
    pub detail: Option<String>,
    pub current: usize,
    pub total: Option<usize>,
    pub done: bool,
    pub cancellable: bool,
}

pub type ProgressCallback = Arc<dyn Fn(TaskProgressEvent) + Send + Sync>;

struct Inner {
    task_id: String,
    title: String,
    cancellable: bool,
    callback: ProgressCallback,
    started: AtomicBool,
    finished: AtomicBool,
    last_emit: Mutex<Option<Instant>>,
    last_current: Mutex<usize>,
    last_total: Mutex<Option<usize>>,
}

/// Reusable progress reporter for long-running domain and store operations.
///
/// Automatically emits a `done: true` event on `Drop` if `start` was called,
/// so early returns or errors can never leave a stuck progress bar in the UI.
#[derive(Clone)]
pub struct ProgressReporter {
    inner: Option<Arc<Inner>>,
}

impl ProgressReporter {
    /// Returns a zero-overhead reporter that discards all events (for unit tests
    /// and non-UI callers).
    #[cfg(test)]
    pub fn noop() -> Self {
        Self { inner: None }
    }

    pub fn new(
        task_id: impl Into<String>,
        title: impl Into<String>,
        cancellable: bool,
        callback: ProgressCallback,
    ) -> Self {
        Self {
            inner: Some(Arc::new(Inner {
                task_id: task_id.into(),
                title: title.into(),
                cancellable,
                callback,
                started: AtomicBool::new(false),
                finished: AtomicBool::new(false),
                last_emit: Mutex::new(None),
                last_current: Mutex::new(0),
                last_total: Mutex::new(None),
            })),
        }
    }

    pub fn start(&self, total: Option<usize>, detail: Option<String>) {
        let Some(ref inner) = self.inner else {
            return;
        };
        inner.started.store(true, Ordering::Relaxed);
        inner.finished.store(false, Ordering::Relaxed);
        if let Ok(mut c) = inner.last_current.lock() {
            *c = 0;
        }
        if let Ok(mut t) = inner.last_total.lock() {
            *t = total;
        }
        if let Ok(mut le) = inner.last_emit.lock() {
            *le = Some(Instant::now());
        }
        (inner.callback)(TaskProgressEvent {
            task_id: inner.task_id.clone(),
            title: inner.title.clone(),
            detail,
            current: 0,
            total,
            done: false,
            cancellable: inner.cancellable,
        });
    }

    pub fn advance(&self, current: usize, total: Option<usize>, detail: Option<String>) {
        let Some(ref inner) = self.inner else {
            return;
        };
        inner.started.store(true, Ordering::Relaxed);
        if let Ok(mut c) = inner.last_current.lock() {
            *c = current;
        }
        if let Ok(mut t) = inner.last_total.lock() {
            *t = total;
        }

        let is_edge = current == 0 || total.is_some_and(|t| current >= t);
        let should_emit = if is_edge {
            if let Ok(mut le) = inner.last_emit.lock() {
                *le = Some(Instant::now());
            }
            true
        } else if let Ok(mut le) = inner.last_emit.lock() {
            match *le {
                Some(prev) if prev.elapsed() < THROTTLE_INTERVAL => false,
                _ => {
                    *le = Some(Instant::now());
                    true
                }
            }
        } else {
            true
        };

        if should_emit {
            (inner.callback)(TaskProgressEvent {
                task_id: inner.task_id.clone(),
                title: inner.title.clone(),
                detail,
                current,
                total,
                done: false,
                cancellable: inner.cancellable,
            });
        }
    }

    pub fn finish(&self) {
        let Some(ref inner) = self.inner else {
            return;
        };
        if !inner.started.load(Ordering::Relaxed) {
            return;
        }
        if inner.finished.swap(true, Ordering::Relaxed) {
            return;
        }
        let current = inner.last_current.lock().map(|c| *c).unwrap_or(0);
        let total = inner.last_total.lock().map(|t| *t).unwrap_or(None);
        (inner.callback)(TaskProgressEvent {
            task_id: inner.task_id.clone(),
            title: inner.title.clone(),
            detail: None,
            current,
            total,
            done: true,
            cancellable: inner.cancellable,
        });
    }
}

impl Drop for ProgressReporter {
    fn drop(&mut self) {
        if let Some(ref inner) = self.inner
            && Arc::strong_count(inner) == 1
        {
            self.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_start_advance_and_single_done_on_drop() {
        let events = Arc::new(Mutex::new(Vec::<TaskProgressEvent>::new()));
        let captured = Arc::clone(&events);
        {
            let reporter = ProgressReporter::new(
                "convert",
                "Converting audio files",
                true,
                Arc::new(move |ev| {
                    captured.lock().unwrap().push(ev);
                }),
            );
            reporter.start(Some(2), Some("Starting".to_owned()));
            reporter.advance(1, Some(2), Some("a.wav".to_owned()));
            reporter.advance(2, Some(2), Some("b.wav".to_owned()));
            reporter.finish();
            // Drop immediately after explicit finish should not emit a second done event.
        }
        let recorded = events.lock().unwrap();
        assert_eq!(recorded.first().unwrap().current, 0);
        assert!(!recorded.first().unwrap().done);
        let done_events: Vec<_> = recorded.iter().filter(|e| e.done).collect();
        assert_eq!(done_events.len(), 1);
        assert_eq!(done_events[0].current, 2);
        assert_eq!(done_events[0].total, Some(2));
        assert!(done_events[0].cancellable);
    }

    #[test]
    fn drop_emits_done_when_finish_not_called() {
        let events = Arc::new(Mutex::new(Vec::<TaskProgressEvent>::new()));
        let captured = Arc::clone(&events);
        {
            let reporter = ProgressReporter::new(
                "import",
                "Importing folder",
                false,
                Arc::new(move |ev| {
                    captured.lock().unwrap().push(ev);
                }),
            );
            reporter.start(None, Some("Scanning...".to_owned()));
        }
        let recorded = events.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        assert!(!recorded[0].done);
        assert!(recorded[1].done);
    }

    #[test]
    fn noop_reporter_never_panics() {
        let r = ProgressReporter::noop();
        r.start(Some(3), None);
        r.advance(1, Some(3), Some("x".to_owned()));
        r.finish();
    }
}
