use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU16, Ordering},
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    thread,
};

use dvda_core::{app::AppOptions, gui::GuiCallbacks};
use dvda_native::media::Callbacks;

use crate::{
    i18n::{Lang, tr},
    logs::{LogBatch, LogWriter},
};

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
    // Deliver the retention decision together with the terminal status. The
    // UI must have released the running state before cleanup can be selected.
    pub retained: Option<(Box<AppOptions>, String)>,
}

pub(crate) enum WorkerEvent {
    Log(LogBatch),
    Status(String, bool),
    Stage(&'static str),
    Finished(TaskFinished),
}

#[derive(Clone)]
pub(crate) struct WorkerEventSender {
    events: Sender<WorkerEvent>,
    progress: Arc<AtomicU16>,
}

impl WorkerEventSender {
    pub(crate) fn new(events: Sender<WorkerEvent>) -> Self {
        Self {
            events,
            progress: Arc::default(),
        }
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
    log: Sender<String>,
    cancel: Arc<AtomicBool>,
    range: (u16, u16),
    last_progress: u16,
}

impl WorkerCallbacks {
    fn new(events: WorkerEventSender, log: Sender<String>, cancel: Arc<AtomicBool>) -> Self {
        Self {
            events,
            log,
            cancel,
            range: (0, 100),
            last_progress: 0,
        }
    }

    fn map_progress(&mut self, completed: u64, total: u64) -> Option<u16> {
        if total == 0 {
            return None;
        }
        let (start, end) = self.range;
        let span = end.saturating_sub(start);
        let delta =
            u16::try_from(u128::from(span) * u128::from(completed.min(total)) / u128::from(total))
                .ok()?;
        let value = start.saturating_add(delta).min(99).max(self.last_progress);
        if value == self.last_progress {
            return None;
        }
        self.last_progress = value;
        Some(value)
    }
}

impl Callbacks for WorkerCallbacks {
    fn emit(&mut self, _stream: i32, text: &str) {
        let _ = self.log.send(text.to_owned());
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
        let stage = match (start, end) {
            dvda_core::gui::BUILD_PREPARE_RANGE => "stage_prepare",
            dvda_core::gui::BUILD_RANGE => "stage_build",
            dvda_core::gui::BUILD_VERIFY_RANGE => "stage_verify",
            _ => "stage_finish",
        };
        let _ = self.events.events.send(WorkerEvent::Stage(stage));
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
    restart: Option<bool>,
    writer: LogWriter,
) -> Result<(), String> {
    thread::Builder::new()
        .name("dvda-task".into())
        .spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| {
                dvda_core::runtime::ensure_initialized()?;
                let bound = options.begin_task(restart, false)?;
                run(bound, events.clone(), cancel, lang, writer)?;
                Ok::<_, String>(())
            }))
            .unwrap_or_else(|_| Err(tr(lang, "worker_failed").to_owned()));
            if let Err(text) = result {
                let _ = events.events.send(WorkerEvent::Finished(TaskFinished {
                    status: TaskStatus::Failed,
                    text,
                    retained: None,
                }));
            }
        })
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn consume_logs(input: &Receiver<String>, events: &Sender<WorkerEvent>, writer: &LogWriter) {
    while let Ok(first) = input.recv() {
        let messages = std::iter::once(first).chain(input.try_iter().take(255));
        let batch = writer.collect(messages);
        if events.send(WorkerEvent::Log(batch)).is_err() {
            break;
        }
    }
    writer.lock_and_flush();
}

fn run(
    options: AppOptions,
    events: WorkerEventSender,
    cancel: Arc<AtomicBool>,
    lang: Lang,
    writer: LogWriter,
) -> Result<(), String> {
    let (log, input) = channel();
    let output = events.events.clone();
    let consumer = thread::Builder::new()
        .name("dvda-log".into())
        .spawn(move || consume_logs(&input, &output, &writer))
        .map_err(|error| error.to_string())?;
    let mut callbacks = WorkerCallbacks::new(events, log, cancel);
    let mut archive = None;
    let mut completion_error = None;
    let (status, text, failure) = catch_unwind(AssertUnwindSafe(|| {
        let outcome = dvda_core::gui::run_command(&options, &mut callbacks);
        archive = outcome.archived_directory;
        completion_error = outcome.completion_error;
        let failure = outcome.failure.unwrap_or_default();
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
            tr(lang, "worker_failed").into(),
        )
    });
    // Closing the input seals this task's history. Publish completion only
    // after the last batch has been enqueued, even on cancellation or panic.
    drop(callbacks.log);
    consumer
        .join()
        .map_err(|_| tr(lang, "worker_failed").to_owned())?;

    let retained = if status == TaskStatus::Succeeded {
        if let Some(path) = archive {
            let message = dvda_core::gui::retained_files_message(lang.code(), &path);
            let _ = callbacks
                .events
                .events
                .send(WorkerEvent::Status(message, false));
        }
        if let Some(error) = completion_error {
            let key = if options.keep_task_files() {
                "archive_failed"
            } else {
                "cleanup_failed"
            };
            let _ = callbacks.events.events.send(WorkerEvent::Status(
                format!("{}: {error}", tr(lang, key)),
                true,
            ));
        }
        // Release the exclusive lease on this worker before enabling Restart.
        drop(options);
        None
    } else {
        Some((Box::new(options), failure))
    };
    let _ = callbacks
        .events
        .events
        .send(WorkerEvent::Finished(TaskFinished {
            status,
            text,
            retained,
        }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stalled_display_receives_every_message_before_completion() {
        let (events, display) = channel();
        let (log, input) = channel();
        let worker = thread::spawn(move || consume_logs(&input, &events, &LogWriter::default()));
        for i in 0..10_000 {
            log.send(format!("frame={i} speed=1")).unwrap();
        }
        log.send("[FAIL] last".into()).unwrap();
        drop(log);
        worker.join().unwrap();

        let mut history = crate::logs::LogStore::new();
        for event in display {
            let WorkerEvent::Log(batch) = event else {
                panic!("unexpected event");
            };
            history.extend(batch);
        }
        history.update_view(Lang::En, true, false, "");
        let text = history.full_text();
        assert_eq!(text.lines().count(), 10_001);
        assert!(text.lines().next().unwrap().contains("frame=0 "));
        assert!(text.lines().last().unwrap().contains("last"));
    }

    #[test]
    fn progress_is_monotonic_and_bounded_until_final_delivery() {
        let (sender, _receiver) = channel();
        let sender = WorkerEventSender::new(sender);
        let mut callbacks = WorkerCallbacks::new(
            sender.clone(),
            channel().0,
            Arc::new(AtomicBool::new(false)),
        );
        callbacks.set_progress_range(6, 82);
        callbacks.progress(1, 10_000);
        callbacks.progress(5000, 10_000);
        callbacks.progress(10_000, 10_000);
        assert_eq!(callbacks.map_progress(0, 100), None);
        assert!(callbacks.map_progress(100, 0).is_none());
        assert_eq!(sender.take_progress(), Ok(82));
        assert_eq!(sender.take_progress(), Err(TryRecvError::Empty));
    }
}
