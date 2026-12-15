//! Asynchronous build log writing and header formatting.
use dvda_native::media::Callbacks;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
    sync::{
        Arc, OnceLock,
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
};

// Bound buffering when the disk cannot keep up. The callback only waits after
// this many records are pending, rather than on each buffered write or flush.
const LOG_QUEUE_CAPACITY: usize = 2048;
const LOG_BATCH_LIMIT: usize = 512;
const WRITE_BUFFER_BYTES: usize = 16 * 1024;

struct Entry {
    stream: i32,
    text: String,
}

pub struct Writer<'a> {
    entries: Option<SyncSender<Entry>>,
    worker: Option<JoinHandle<()>>,
    failure: Arc<OnceLock<String>>,
    caller: &'a mut dyn Callbacks,
    failure_reported: bool,
}

impl Drop for Writer<'_> {
    fn drop(&mut self) {
        let _ = self.finish_inner();
    }
}

fn write_entries(file: &mut impl Write, receiver: &Receiver<Entry>, failure: &OnceLock<String>) {
    if let Err(error) = write_batches(file, receiver) {
        let _ = failure.set(error.to_string());
        // Allow a producer waiting for queue space to finish and report the
        // first I/O error even if it still has messages for the GUI.
        while receiver.recv().is_ok() {}
    }
}

fn write_batches(file: &mut impl Write, receiver: &Receiver<Entry>) -> std::io::Result<()> {
    while let Ok(first) = receiver.recv() {
        let mut flush = false;
        for entry in std::iter::once(first).chain(receiver.try_iter().take(LOG_BATCH_LIMIT - 1)) {
            flush = flush || entry.stream == 2 || crate::log_view::problem(&entry.text);
            writeln!(file, "{}", entry.text)?;
        }
        if flush {
            file.flush()?;
        }
    }
    file.flush()
}

impl<'a> Writer<'a> {
    /// Open an append-only build log, creating its parent directories as needed.
    ///
    /// # Errors
    ///
    /// Returns an error if a parent directory cannot be created or the log file
    /// cannot be opened for appending.
    pub fn open(path: &Path, caller: &'a mut dyn Callbacks) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        let (entries, receiver) = mpsc::sync_channel(LOG_QUEUE_CAPACITY);
        let failure = Arc::new(OnceLock::new());
        let worker_failure = Arc::clone(&failure);
        let worker = thread::Builder::new()
            .name("dvda-buildlog".into())
            .spawn(move || {
                let mut file = BufWriter::with_capacity(WRITE_BUFFER_BYTES, file);
                write_entries(&mut file, &receiver, &worker_failure);
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            entries: Some(entries),
            worker: Some(worker),
            failure,
            caller,
            failure_reported: false,
        })
    }

    fn report_failure(&mut self) {
        if self.failure_reported {
            return;
        }
        if let Some(error) = self.failure.get() {
            self.failure_reported = true;
            self.caller
                .emit(2, &format!("Cannot write build log: {error}"));
        }
    }

    fn finish_inner(&mut self) -> Result<(), String> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        // Closing the only sender makes the worker drain the FIFO, flush the
        // file and exit. No producer is waiting on the remaining entries.
        drop(self.entries.take());
        if worker.join().is_err() {
            let _ = self
                .failure
                .set("The build log writer stopped unexpectedly".into());
        }
        self.report_failure();
        match self.failure.get() {
            Some(error) => Err(format!("Cannot write build log: {error}")),
            None => Ok(()),
        }
    }

    /// Finishes all queued writes and flushes the file before verification.
    /// Call this before code that reads the build log as audit evidence. If the
    /// worker failed, the error is reported through the wrapped callback once
    /// and also returned to the caller. Dropping the writer performs the same
    /// join when callers do not need the write result.
    ///
    /// # Errors
    /// Returns an error if writing, flushing, or joining the writer failed.
    pub fn finish(mut self) -> Result<(), String> {
        self.finish_inner()
    }
}

impl Callbacks for Writer<'_> {
    fn emit(&mut self, stream: i32, text: &str) {
        if let Some(entries) = &self.entries
            && entries
                .send(Entry {
                    stream,
                    text: text.to_owned(),
                })
                .is_err()
        {
            let _ = self
                .failure
                .set("The build log writer stopped unexpectedly".into());
        }
        self.report_failure();
        self.caller.emit(stream, text);
    }

    fn cancelled(&mut self) -> bool {
        self.failure.get().is_some() || self.caller.cancelled()
    }

    fn progress(&mut self, completed: u64, total: u64) {
        self.report_failure();
        self.caller.progress(completed, total);
    }
}

/// Format the build log header as a JSON array of lines.
///
/// # Errors
///
/// Returns an error if the operation is not `build.log_header` or the request
/// is not a JSON object. Missing header fields use their default values.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatch preserves the owned-request API used by crate::dispatch"
)]
pub fn dispatch(operation: &str, request: Value) -> Result<Value, String> {
    if operation != "build.log_header" {
        return Err(format!("Unsupported build log operation: {operation}"));
    }
    let object = request.as_object().ok_or("Expected build log request")?;
    let dry_run = object
        .get("DryRun")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let generated = text(object, "Generated");
    let output = text(object, "FinalDirectory");
    let iso_prefix = text(object, "IsoPrefix");
    let title = text(object, "Title");
    let mut lines = vec![
        String::new(),
        "=".repeat(60),
        format!(
            "[Rust build]{} {generated}",
            if dry_run { " [DRY-RUN]" } else { "" }
        ),
        "  dvda-author : in-process Rust author".into(),
        "  ISO writer  : dvda-author in-process C writer".into(),
        format!("  output      : {output}"),
        format!("  iso prefix  : {iso_prefix}"),
        format!("  title       : {title}"),
    ];
    if dry_run {
        lines.push("  注: dry-run 未执行 dvda-author，本文件不含轨道表；".into());
        lines.push("      审计请用 build.log（上次真出盘）。".into());
    }
    lines.push("=".repeat(60));
    Ok(json!(lines))
}

fn text(object: &serde_json::Map<String, Value>, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestCallbacks {
        lines: Vec<(i32, String)>,
    }

    impl Callbacks for TestCallbacks {
        fn emit(&mut self, stream: i32, text: &str) {
            self.lines.push((stream, text.to_owned()));
        }

        fn cancelled(&mut self) -> bool {
            false
        }
    }

    struct FailingWriter {
        remaining: usize,
    }

    impl Write for FailingWriter {
        fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
            if self.remaining == 0 {
                return Err(std::io::Error::other("simulated disk full"));
            }
            let count = buffer.len().min(self.remaining);
            self.remaining -= count;
            Ok(count)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn queued_log_finishes_in_order_and_forwards_to_host() {
        let path = std::env::temp_dir().join(format!(
            "dvda-buildlog-{}-{}.log",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut callbacks = TestCallbacks::default();
        let mut writer = Writer::open(&path, &mut callbacks).unwrap();
        for index in 0..3000 {
            let stream = if index % 509 == 0 { 2 } else { 1 };
            writer.emit(stream, &format!("line {index}"));
        }
        writer.finish().unwrap();
        assert_eq!(callbacks.lines.len(), 3000);
        let saved = fs::read_to_string(&path).unwrap();
        let mut lines = saved.lines();
        for (index, (_, message)) in callbacks.lines.iter().enumerate() {
            let expected = format!("line {index}");
            assert_eq!(lines.next(), Some(expected.as_str()));
            assert_eq!(message, &expected);
        }
        assert!(lines.next().is_none());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_write_failure_drains_queued_entries_and_records_the_first_error() {
        let (sender, receiver) = mpsc::sync_channel(2);
        let failure = Arc::new(OnceLock::new());
        let worker_failure = Arc::clone(&failure);
        let worker = thread::spawn(move || {
            let mut sink = FailingWriter { remaining: 8 };
            write_entries(&mut sink, &receiver, &worker_failure);
        });
        for index in 0..32 {
            sender
                .send(Entry {
                    stream: if index == 0 { 2 } else { 1 },
                    text: format!("message {index}"),
                })
                .unwrap();
        }
        drop(sender);
        worker.join().unwrap();
        assert_eq!(
            failure.get().map(String::as_str),
            Some("simulated disk full")
        );
    }

    #[test]
    fn formats_formal_and_dry_run_headers() {
        let request = json!({
            "DryRun":true,"Generated":"2026-10-05 12:34:56",
            "FinalDirectory":"out",
            "IsoPrefix":"disc","Title":"Title"
        });
        let lines = dispatch("build.log_header", request).unwrap();
        assert_eq!(lines[0], "");
        assert_eq!(lines[2], "[Rust build] [DRY-RUN] 2026-10-05 12:34:56");
        assert!(lines[8].as_str().unwrap().contains("dry-run"));
        assert!(lines[9].as_str().unwrap().contains("build.log"));
        assert_eq!(lines[10], "=".repeat(60));
    }
}
