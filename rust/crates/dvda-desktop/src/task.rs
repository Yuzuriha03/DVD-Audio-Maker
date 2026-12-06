use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering},
        mpsc::{Sender, TryRecvError},
    },
    thread,
};

use dvda_core::{app::AppOptions, gui::GuiCallbacks};
use dvda_native::media::Callbacks;
use serde_json::Value;

use crate::i18n::{Lang, tr};

const LOG_QUEUE_CAPACITY: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskStatus {
    Failed,
    Succeeded,
    Cancelled,
}

#[derive(Debug)]
pub(crate) struct TaskFinished {
    pub status: TaskStatus,
    pub text: String,
}

pub(crate) enum WorkerEvent {
    Log(String),
    Retention {
        options: Box<AppOptions>,
        cancelled: bool,
        error: String,
    },
    Finished(TaskFinished),
}

#[derive(Clone)]
pub(crate) struct WorkerEventSender {
    events: Sender<WorkerEvent>,
    queued_logs: Arc<AtomicUsize>,
    progress: Arc<AtomicU16>,
}

impl WorkerEventSender {
    pub(crate) fn new(events: Sender<WorkerEvent>) -> Self {
        Self {
            events,
            queued_logs: Arc::default(),
            progress: Arc::default(),
        }
    }

    fn log(&self, text: &str) {
        // Bound logs while keeping space for terminal events in the same FIFO.
        if self
            .queued_logs
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                (count < LOG_QUEUE_CAPACITY).then_some(count + 1)
            })
            .is_ok()
            && self.events.send(WorkerEvent::Log(text.to_owned())).is_err()
        {
            self.log_received();
        }
    }

    pub(crate) fn log_received(&self) {
        self.queued_logs.fetch_sub(1, Ordering::Relaxed);
    }

    pub(crate) fn take_progress(&self) -> Result<u16, TryRecvError> {
        match self.progress.swap(0, Ordering::Relaxed) {
            0 => Err(TryRecvError::Empty),
            value => Ok(value),
        }
    }
}

pub(crate) struct WorkerCallbacks {
    events: WorkerEventSender,
    cancel: Arc<AtomicBool>,
    range: (u16, u16),
    last_progress: u16,
}

impl WorkerCallbacks {
    fn new(events: WorkerEventSender, cancel: Arc<AtomicBool>) -> Self {
        Self {
            events,
            cancel,
            range: (0, 100),
            last_progress: 0,
        }
    }

    fn map_progress(&mut self, completed: u64, total: u64) -> Option<u16> {
        if total == 0 {
            return None;
        }
        let portion = u16::try_from(
            completed
                .min(total)
                .saturating_mul(100)
                .checked_div(total)
                .unwrap_or(100),
        )
        .ok()?;
        let (start, end) = self.range;
        let value = (start + end.saturating_sub(start).saturating_mul(portion) / 100)
            .min(99)
            .max(self.last_progress);
        if value == self.last_progress {
            return None;
        }
        self.last_progress = value;
        Some(value)
    }
}

impl Callbacks for WorkerCallbacks {
    fn emit(&mut self, _stream: i32, text: &str) {
        self.events.log(text);
    }

    fn cancelled(&mut self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn progress(&mut self, completed: u64, total: u64) {
        if let Some(value) = self.map_progress(completed, total) {
            self.events.progress.store(value, Ordering::Relaxed);
        }
    }
}

impl GuiCallbacks for WorkerCallbacks {
    fn set_progress_range(&mut self, start: u64, end: u64) {
        let start = u16::try_from(start.min(100)).unwrap_or(100);
        let end = u16::try_from(end.min(100)).unwrap_or(100);
        self.range = (start, end.max(start));
        self.progress(0, 100);
    }

    fn as_callbacks(&mut self) -> &mut dyn Callbacks {
        self
    }
}

pub(crate) fn spawn(
    options: AppOptions,
    events: WorkerEventSender,
    cancel: Arc<AtomicBool>,
    lang: Lang,
) -> Result<(), String> {
    thread::Builder::new()
        .name("dvda-task".into())
        .spawn(move || run(options, events, cancel, lang))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn run(options: AppOptions, events: WorkerEventSender, cancel: Arc<AtomicBool>, lang: Lang) {
    let mut callbacks = WorkerCallbacks::new(events, cancel);
    let (status, text, failure) = catch_unwind(AssertUnwindSafe(|| {
        let outcome = dvda_core::gui::run_command(&options, &mut callbacks);
        emit_preparation_issues(&mut callbacks, &outcome.preparation_issues);
        emit_diagnostics(&mut callbacks, &outcome.diagnostics);
        let failure = outcome.failure.clone().unwrap_or_default();
        if outcome.cancelled {
            (
                TaskStatus::Cancelled,
                tr(lang, "cancelled_detail").to_owned(),
                failure,
            )
        } else if outcome.succeeded {
            (TaskStatus::Succeeded, tr(lang, "done").to_owned(), failure)
        } else if failure.is_empty() {
            (TaskStatus::Failed, tr(lang, "failed").to_owned(), failure)
        } else {
            (
                TaskStatus::Failed,
                format!("{}: {failure}", tr(lang, "failed_build")),
                failure,
            )
        }
    }))
    .unwrap_or_else(|_| {
        (
            TaskStatus::Failed,
            tr(lang, "failed").to_owned(),
            "The production worker panicked".into(),
        )
    });

    if status != TaskStatus::Succeeded {
        let _ = callbacks.events.events.send(WorkerEvent::Retention {
            options: Box::new(options),
            cancelled: status == TaskStatus::Cancelled,
            error: failure,
        });
    }
    let _ = callbacks
        .events
        .events
        .send(WorkerEvent::Finished(TaskFinished { status, text }));
}

fn emit_preparation_issues(
    callbacks: &mut dyn Callbacks,
    issues: &[dvda_core::preparation::models::Issue],
) {
    for issue in issues {
        let mut text = format!("[{}] {}\n    {}", issue.level, issue.title, issue.reason);
        if !issue.path.is_empty() {
            text.push_str("\n    ");
            text.push_str(&issue.path);
        }
        for detail in &issue.detail {
            text.push_str("\n    ");
            text.push_str(detail);
        }
        callbacks.emit(if issue.level == "FAIL" { 2 } else { 1 }, &text);
    }
}

fn emit_diagnostics(callbacks: &mut dyn Callbacks, diagnostics: &[Value]) {
    for diagnostic in diagnostics {
        if let Some(message) = diagnostic.get("Message").and_then(Value::as_str) {
            let severity = diagnostic
                .get("Severity")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let code = diagnostic.get("Code").and_then(Value::as_str).unwrap_or("");
            let prefix = match severity {
                2 => "[错误]",
                1 => "[警告]",
                _ => "[信息]",
            };
            callbacks.emit(
                if severity == 2 { 2 } else { 1 },
                &format!("{prefix} {message} [{code}]"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn progress_is_monotonic_and_bounded_until_final_delivery() {
        let (sender, _receiver) = channel();
        let sender = WorkerEventSender::new(sender);
        let mut callbacks = WorkerCallbacks::new(sender.clone(), Arc::new(AtomicBool::new(false)));
        callbacks.set_progress_range(15, 65);
        callbacks.progress(50, 100);
        callbacks.progress(100, 100);
        assert_eq!(callbacks.map_progress(0, 100), None);
        assert!(callbacks.map_progress(100, 0).is_none());
        assert_eq!(sender.take_progress(), Ok(65));
        assert_eq!(sender.take_progress(), Err(TryRecvError::Empty));
    }
}
