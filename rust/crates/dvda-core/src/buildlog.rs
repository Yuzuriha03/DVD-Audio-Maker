//! Build log header formatting.
use dvda_native::media::Callbacks;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
};

pub struct Writer<'a> {
    file: BufWriter<fs::File>,
    caller: &'a mut dyn Callbacks,
    failed: bool,
}
impl Drop for Writer<'_> {
    fn drop(&mut self) {
        if !self.failed {
            let _ = self.file.flush();
        }
    }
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
        Ok(Self {
            file: BufWriter::with_capacity(16 * 1024, file),
            caller,
            failed: false,
        })
    }
}
impl Callbacks for Writer<'_> {
    fn emit(&mut self, stream: i32, text: &str) {
        if !self.failed {
            let write_result = writeln!(self.file, "{text}").and_then(|()| {
                if stream == 2 || crate::log_view::problem(text) {
                    self.file.flush()
                } else {
                    Ok(())
                }
            });
            if let Err(error) = write_result {
                self.failed = true;
                self.caller
                    .emit(2, &format!("Cannot write build log: {error}"));
            }
        }
        self.caller.emit(stream, text);
    }
    fn cancelled(&mut self) -> bool {
        self.failed || self.caller.cancelled()
    }

    fn progress(&mut self, completed: u64, total: u64) {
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
