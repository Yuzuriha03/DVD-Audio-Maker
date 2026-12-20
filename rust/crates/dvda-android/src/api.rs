//! `flutter_rust_bridge` bindings over the real dvda-core application entrypoints.
//!
//! No orchestration or log rules live here: Flutter passes a desktop-compatible
//! profile JSON and the binding calls the shared `dvda_core::gui` task sequence
//! and `dvda_core::log_view` formatting, forwarding progress and cancellation.
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use dvda_core::app::AppOptions;
use dvda_core::gui;
use dvda_native::media::Callbacks;
use flutter_rust_bridge::frb;

static LOG: LazyLock<Mutex<LogHistory>> = LazyLock::new(|| Mutex::new(LogHistory::default()));
// Admission and cancellation share one atomic so starting a task cannot erase a
// cancellation delivered before the asynchronous FRB worker was scheduled.
static TASK_STATE: AtomicU8 = AtomicU8::new(0);
const TASK_ACTIVE: u8 = 1;
const CANCEL_REQUESTED: u8 = 2;
static PRIVATE_ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);
static DONE: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(PROGRESS_TOTAL);
static TEXT: Mutex<String> = Mutex::new(String::new());

/// Progress uses a per-mille (0.1%) scale on the Flutter side for smooth movement.
const PROGRESS_TOTAL: u64 = 1000;
/// Build verification is done (92%), awaiting SAF export (92% -> 99%).
const DELIVERY_PENDING_PROGRESS: u64 = 920;
/// SAF export succeeded, awaiting final workspace cleanup (99% -> 100%).
const CLEANUP_PENDING_PROGRESS: u64 = 990;

struct ProfileRun {
    is_build: bool,
}

impl ProfileRun {
    fn admit(is_build: bool) -> Option<Self> {
        TASK_STATE
            .try_update(Ordering::AcqRel, Ordering::Acquire, |state| {
                (state & TASK_ACTIVE == 0).then_some(state | TASK_ACTIVE)
            })
            .ok()?;
        Some(Self { is_build })
    }
}

impl Drop for ProfileRun {
    fn drop(&mut self) {
        let clear = if self.is_build {
            TASK_ACTIVE | CANCEL_REQUESTED
        } else {
            TASK_ACTIVE
        };
        TASK_STATE.fetch_and(!clear, Ordering::AcqRel);
    }
}

fn cancellation_requested() -> bool {
    TASK_STATE.load(Ordering::Acquire) & CANCEL_REQUESTED != 0
}

/// Verify and install the bundled font received from the Android asset reader.
///
/// # Errors
/// Returns an error for invalid asset data or failed private file installation.
#[expect(
    clippy::needless_pass_by_value,
    reason = "The asynchronous FRB entry point owns its decoded inputs"
)]
pub fn install_runtime_font(
    files_dir: String,
    package_stamp: String,
    asset: Vec<u8>,
) -> Result<String, String> {
    const FONT_NAME: &str = "DvdaNotoCJK-Regular.ttc";
    const FONT_SIZE: usize = 14_251_880;
    const FONT_SHA256: &str = "B0668861FA47B917873A1E670062F64C0EA5708B7F9DB6941C4ED79FB6525131";
    static INSTALL: Mutex<()> = Mutex::new(());

    let _guard = INSTALL.lock().map_err(|e| e.to_string())?;
    let root = fs::canonicalize(&files_dir).map_err(|error| error.to_string())?;
    *PRIVATE_ROOT.lock().map_err(|error| error.to_string())? = Some(root.clone());
    let directory = root.join("runtime").join("fonts");
    let target = directory.join(FONT_NAME);
    let marker = directory.join(format!(".{FONT_NAME}.sha256"));
    let stamp = format!("{package_stamp}:{}", FONT_SHA256.to_ascii_lowercase());
    let expected_size = u64::try_from(FONT_SIZE).map_err(|error| error.to_string())?;
    if fs::read_to_string(&marker).is_ok_and(|value| value == stamp)
        && target
            .metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() == expected_size)
        && fs::File::open(&target).is_ok_and(|file| {
            file.metadata()
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() == expected_size)
                && dvda_core::hash::reader_digest(file).is_ok_and(|digest| digest == FONT_SHA256)
        })
    {
        return Ok(target.to_string_lossy().into_owned());
    }
    let font =
        dvda_native::compression_xz::decompress(&asset, FONT_SIZE).map_err(|e| e.to_string())?;
    if font.len() != FONT_SIZE || dvda_core::hash::hex_digest(&font) != FONT_SHA256 {
        return Err("Bundled menu font SHA-256 mismatch".into());
    }
    dvda_core::preparation::state::write_bytes(&target, &font).map_err(|e| e.message)?;
    dvda_core::preparation::state::write_bytes(&marker, stamp.as_bytes()).map_err(|e| e.message)?;
    Ok(target.to_string_lossy().into_owned())
}

pub struct ProgressSnapshot {
    pub done: u64,
    pub total: u64,
    pub text: String,
    pub log: String,
    pub log_revision: u64,
    pub log_reset: bool,
    pub log_session: u64,
}

#[derive(Default)]
struct LogHistory {
    // Each reset reserves one revision, even if the next task has no messages.
    base: u64,
    visible: Vec<Arc<str>>,
    raw_session: u64,
    raw: Vec<Arc<str>>,
}

impl LogHistory {
    fn revision(&self) -> u64 {
        self.base + self.visible.len() as u64
    }

    fn since(&self, last: u64) -> (u64, u64, bool, Vec<Arc<str>>) {
        let revision = self.revision();
        let reset = last < self.base || last > revision;
        let from = if reset {
            0
        } else {
            usize::try_from(last - self.base).unwrap_or_default()
        };
        (revision, self.base, reset, self.visible[from..].to_vec())
    }
}

fn history() -> MutexGuard<'static, LogHistory> {
    LOG.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn begin_log(build: bool) {
    let mut log = history();
    log.base = log.revision() + 1;
    let old = std::mem::take(&mut log.visible);
    // A separate finish/discard action must not destroy the export snapshot.
    let raw = build.then(|| {
        log.raw_session = log.base;
        std::mem::take(&mut log.raw)
    });
    drop(log);
    drop((old, raw));
}

#[cfg(test)]
fn clear_log() {
    begin_log(true);
}

fn push_log(text: &str) {
    let raw: Arc<str> = text.into();
    let mut entry = None;
    let mut multiline = String::new();
    let _ = dvda_core::log_view::classify_message(text, false, false, |line| {
        if line.update_activity {
            set_text(line.raw);
        }
        if line.retain {
            if line.raw.len() == text.len() {
                entry = Some(Arc::clone(&raw));
            } else {
                if !multiline.is_empty() {
                    multiline.push('\n');
                }
                multiline.push_str(line.raw);
            }
        }
    });
    if !multiline.is_empty() {
        entry = Some(Arc::from(multiline));
    }
    let mut log = history();
    if log.raw_session == log.base {
        log.raw.push(raw);
    }
    if let Some(entry) = entry {
        log.visible.push(entry);
    }
}

fn task_log() -> String {
    let entries = history().visible.clone();
    entries.join("\n")
}

fn raw_task_log(session: u64) -> Result<String, String> {
    let log = history();
    if session == 0 || session != log.raw_session {
        return Err("The selected task log is unavailable".into());
    }
    let entries = log.raw.clone();
    drop(log);
    Ok(entries.join("\n"))
}

fn set_text(text: &str) {
    if let Ok(mut slot) = TEXT.lock() {
        // Keep the complete structured event: truncating it produced invalid
        // JSON that the shared formatter could not localize, so raw [TASK] JSON
        // leaked into the progress label.
        text.clone_into(&mut slot);
    }
}

struct Forward {
    start: u64,
    end: u64,
    last: u64,
    /// App-private source mirror and the user-visible folder it represents.
    source_display: Option<(PathBuf, PathBuf)>,
}

impl Forward {
    const fn stage(start: u64, end: u64) -> Self {
        Self {
            start,
            end,
            last: start,
            source_display: None,
        }
    }

    /// Maps the app-private source mirror back to the folder the user picked.
    /// Windows passes no display key, so its log text is unchanged.
    fn with_source_display(mut self, options: &AppOptions) -> Self {
        let display = options.text("SourceDirectoryDisplay");
        let actual = options.path("SourceDirectory");
        // An empty actual root must never be replaced everywhere in a message.
        if !display.is_empty() && !actual.as_os_str().is_empty() {
            self.source_display = Some((actual, PathBuf::from(display)));
        }
        self
    }
}

impl Callbacks for Forward {
    fn emit(&mut self, _stream: i32, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        if let Some((actual, display)) = &self.source_display {
            push_log(&dvda_core::gui::display_product_message(
                actual,
                Some(display),
                text,
            ));
        } else {
            push_log(text);
        }
    }

    fn cancelled(&mut self) -> bool {
        cancellation_requested()
    }

    fn progress(&mut self, completed: u64, total: u64) {
        let total = total.max(1);
        let span = self.end.saturating_sub(self.start);
        let fraction = u128::from(completed.min(total)) * u128::from(span) / u128::from(total);
        let target = self
            .start
            .saturating_add(u64::try_from(fraction).unwrap_or(span));
        let done = target.max(self.last).min(PROGRESS_TOTAL);
        self.last = done;
        DONE.store(done, Ordering::Relaxed);
        TOTAL.store(PROGRESS_TOTAL, Ordering::Relaxed);
    }
}

impl gui::GuiCallbacks for Forward {
    fn product_delivery(&mut self) -> gui::ProductDelivery {
        // The user's final folder lives behind SAF; the shared build sequence
        // publishes into a task-owned transport folder and the Flutter SAF
        // adapter exports it after verification.
        gui::ProductDelivery::PlatformPending
    }

    fn set_progress_range(&mut self, start: u64, end: u64) {
        let scale = PROGRESS_TOTAL / 100;
        let scaled_start = start.min(100).saturating_mul(scale);
        let scaled_end = end.min(100).saturating_mul(scale).max(scaled_start);
        self.start = scaled_start;
        self.end = scaled_end;
        self.last = self.last.max(scaled_start);
        DONE.store(self.last, Ordering::Relaxed);
        TOTAL.store(PROGRESS_TOTAL, Ordering::Relaxed);
    }

    fn as_callbacks(&mut self) -> &mut dyn Callbacks {
        self
    }
}

fn outcome_with_log(
    ok: bool,
    cancelled: bool,
    message: &str,
    diagnostics: &serde_json::Value,
    log: &str,
    delivery_directory: Option<&Path>,
) -> String {
    serialize_outcome(
        ok,
        cancelled,
        message,
        diagnostics,
        log,
        delivery_directory,
        (0, PROGRESS_TOTAL),
    )
}

fn task_outcome_with_log(
    ok: bool,
    cancelled: bool,
    message: &str,
    diagnostics: &serde_json::Value,
    log: &str,
    delivery_directory: Option<&Path>,
) -> String {
    serialize_outcome(
        ok,
        cancelled,
        message,
        diagnostics,
        log,
        delivery_directory,
        (DONE.load(Ordering::Relaxed), TOTAL.load(Ordering::Relaxed)),
    )
}

fn serialize_outcome(
    ok: bool,
    cancelled: bool,
    message: &str,
    diagnostics: &serde_json::Value,
    log: &str,
    delivery_directory: Option<&Path>,
    (progress_done, progress_total): (u64, u64),
) -> String {
    serde_json::json!({
        "Ok": ok,
        "Cancelled": cancelled,
        "Message": message,
        "Diagnostics": diagnostics,
        "Log": log,
        "LogSession": if log.is_empty() { 0 } else { history().base },
        "ProgressDone": progress_done,
        "ProgressTotal": progress_total,
        // Present only while the platform still has to export the product;
        // Flutter exports exactly this task-local folder before finishing.
        "FinalDirectory": delivery_directory.map(|path| path.to_string_lossy().into_owned()),
    })
    .to_string()
}

fn map_display_paths(value: &mut serde_json::Value, actual: &Path, display: &Path) {
    match value {
        serde_json::Value::String(text) => {
            *text = dvda_core::gui::display_product_message(actual, Some(display), text);
        }
        serde_json::Value::Array(items) => {
            for item in items {
                map_display_paths(item, actual, display);
            }
        }
        serde_json::Value::Object(fields) => {
            for field in fields.values_mut() {
                map_display_paths(field, actual, display);
            }
        }
        _ => {}
    }
}
/// Clean-install Android font runtime: `<files>/runtime`, derived from the
/// existing app-private `<files>/build` directory.
///
/// The Android bridge installs the decoded `DvdaNotoCJK-Regular.ttc` there. The
/// shared menu runtime path (`DVDA_MENU_NATIVE_DIR`) stays the only resolver;
/// Windows never calls this adapter and keeps its embedded runtime path.
fn android_menu_runtime_directory(build: &Path) -> Option<PathBuf> {
    let files = build.parent()?;
    let runtime = files.join("runtime");
    runtime
        .join("fonts")
        .join("DvdaNotoCJK-Regular.ttc")
        .is_file()
        .then_some(runtime)
}

/// Adds the clean-install runtime folder as a profile property for this task.
///
/// The host already passes the app-private `DVDA_BUILD_DIR`; the packaged TTC
/// therefore lives at its sibling `runtime/fonts/DvdaNotoCJK-Regular.ttc`. The
/// shared menu runtime resolver only sees the ordinary profile property, so no
/// process-global environment or platform font rule is introduced.
fn with_android_menu_runtime(profile_json: String) -> String {
    let Ok(mut profile) = serde_json::from_str::<serde_json::Value>(&profile_json) else {
        return profile_json;
    };
    let Some(build) = profile
        .get("Values")
        .and_then(|values| values.get("DVDA_BUILD_DIR"))
        .and_then(serde_json::Value::as_str)
        .map(PathBuf::from)
    else {
        return profile_json;
    };
    let Some(runtime) = android_menu_runtime_directory(&build) else {
        return profile_json;
    };
    if let Some(values) = profile
        .get_mut("Values")
        .and_then(serde_json::Value::as_object_mut)
    {
        values.insert(
            "DVDA_MENU_NATIVE_DIR".into(),
            serde_json::Value::String(runtime.to_string_lossy().into_owned()),
        );
    }
    serde_json::to_string(&profile).unwrap_or(profile_json)
}
// Resolve existing ancestors before creating anything. A dangling symlink
// must fail canonicalization rather than be treated as a missing directory.
fn canonical_allow_missing(path: &Path) -> std::io::Result<PathBuf> {
    let mut ancestor = path;
    let mut missing = Vec::new();
    loop {
        match fs::symlink_metadata(ancestor) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let Some((parent, name)) = ancestor.parent().zip(ancestor.file_name()) else {
                    return Err(error);
                };
                missing.push(name);
                ancestor = parent;
            }
            result => {
                result?;
                let mut canonical = fs::canonicalize(ancestor)?;
                canonical.extend(missing.into_iter().rev());
                return Ok(canonical);
            }
        }
    }
}

fn bridge_directory(profile_json: &str) -> Result<PathBuf, String> {
    let value: serde_json::Value = serde_json::from_str(profile_json)
        .map_err(|error| format!("Cannot parse task profile: {error}"))?;
    let build = value
        .get("Values")
        .and_then(|values| values.get("DVDA_BUILD_DIR"))
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("Task profile has no app-private DVDA_BUILD_DIR")?;
    let build = Path::new(build);
    let proc_fds = Path::new("/proc/self/fd");
    if !build.is_absolute()
        || build.components().any(|part| part == Component::ParentDir)
        || build.starts_with(proc_fds)
    {
        return Err(format!("Invalid task build directory: {}", build.display()));
    }

    let private_root = PRIVATE_ROOT
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let private_root = match std::env::var_os("DVDA_ANDROID_PRIVATE_DIR") {
        Some(root) => Some(
            fs::canonicalize(root)
                .map_err(|error| format!("Cannot resolve app-private directory: {error}"))?,
        ),
        None => private_root,
    };
    #[cfg(target_os = "android")]
    if private_root.is_none() {
        return Err("App-private directory has not been initialized".into());
    }
    let directory = |path: &Path| {
        canonical_allow_missing(path)
            .map_err(|error| format!("Cannot resolve {}: {error}", path.display()))
    };
    let canonical_build = directory(build)?;
    let bridge = directory(&canonical_build.join(".bridge"))?;
    if private_root
        .as_ref()
        .is_some_and(|root| !canonical_build.starts_with(root) || !bridge.starts_with(root))
    {
        return Err(
            "Task build and bridge directories must be inside the app-private directory".into(),
        );
    }
    Ok(bridge)
}

#[derive(Debug)]
struct TemporaryProfile(PathBuf);

impl TemporaryProfile {
    fn create(profile_json: &str) -> Result<Self, String> {
        static NEXT_SUFFIX: AtomicU64 = AtomicU64::new(0);
        let directory = bridge_directory(profile_json)?;
        fs::create_dir_all(&directory).map_err(|error| {
            format!(
                "Cannot create Android bridge directory {}: {error}",
                directory.display()
            )
        })?;
        loop {
            let suffix = NEXT_SUFFIX.fetch_add(1, Ordering::Relaxed);
            let path = directory.join(format!("profile-{}-{suffix}.json", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    let profile = Self(path);
                    // Close the file before the path guard removes it on error or unwind.
                    let mut file = file;
                    file.write_all(profile_json.as_bytes()).map_err(|error| {
                        format!("Cannot write task profile {}: {error}", profile.0.display())
                    })?;
                    return Ok(profile);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(format!(
                        "Cannot create task profile {}: {error}",
                        path.display()
                    ));
                }
            }
        }
    }
}

impl Drop for TemporaryProfile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[frb]
pub fn run_profile(profile_json: String, action: String) -> String {
    let is_build = match action.as_str() {
        "status" => return run_readonly_status(&profile_json),
        "build" | "build_continue" | "build_restart" => true,
        "discard" | "finish_delivery" => false,
        _ => {
            return task_outcome_with_log(
                false,
                false,
                &format!("Unknown profile action: {action}"),
                &serde_json::Value::Null,
                "",
                None,
            );
        }
    };
    let Some(_run) = ProfileRun::admit(is_build) else {
        return task_outcome_with_log(
            false,
            false,
            "Another profile action is already running",
            &serde_json::Value::Null,
            "",
            None,
        );
    };
    run_admitted_profile(profile_json, &action, is_build)
}

fn run_readonly_status(profile_json: &str) -> String {
    let result = TemporaryProfile::create(profile_json).and_then(|profile| {
        AppOptions::load(Some(&profile.0)).map(|options| options.has_unfinished_task())
    });
    match result {
        Ok(unfinished) => {
            let value = serde_json::json!({"Ok": true, "Unfinished": unfinished});
            outcome_with_log(
                true,
                false,
                &value.to_string(),
                &serde_json::Value::Null,
                "",
                None,
            )
        }
        Err(error) => outcome_with_log(false, false, &error, &serde_json::Value::Null, "", None),
    }
}

fn log_admitted_paths(options: &AppOptions) -> Option<(PathBuf, PathBuf)> {
    let source_display = options.text("SourceDirectoryDisplay");
    let source_actual = options.path("SourceDirectory");
    // The user's product lives in the SAF-selected folder. The task profile
    // carries that user-visible location only for logs; the shared build
    // sequence publishes into its task-owned transport folder internally.
    let final_display = options.text("FinalDirectoryDisplay");
    let final_display = if final_display.is_empty() {
        options.path("FinalDirectory").display().to_string()
    } else {
        final_display
    };
    push_log(&format!(
        "[bridge] build={} src={} final={}",
        options.path("BuildDirectory").display(),
        if source_display.is_empty() {
            source_actual.display().to_string()
        } else {
            source_display.clone()
        },
        final_display
    ));
    (!source_display.is_empty() && !source_actual.as_os_str().is_empty())
        .then(|| (source_actual, PathBuf::from(source_display)))
}

fn execute_admitted_action(
    profile_path: &Path,
    action: &str,
    delivery_directory: &mut Option<PathBuf>,
    source: &mut Option<(PathBuf, PathBuf)>,
    cancelled: &mut bool,
) -> Result<(bool, String, serde_json::Value), String> {
    let options = AppOptions::load(Some(profile_path))?;
    *source = log_admitted_paths(&options);
    match action {
        "discard" => {
            // The GUI discards progress before binding a task workspace, so
            // the bridge removes the unfinished task directory directly.
            let discarded = options.discard_progress()?;
            Ok((
                true,
                serde_json::json!({"Ok": true, "Discarded": discarded}).to_string(),
                serde_json::Value::Null,
            ))
        }
        "finish_delivery" => {
            // The shared lifecycle owns the transport copy and retained files.
            let outcome = gui::finish_after_delivery(&options, true);
            // Only a successful shared finish may show 100%; a failed finish
            // keeps the pending-delivery value and the workspace for retry.
            DONE.store(
                if outcome.finished {
                    PROGRESS_TOTAL
                } else {
                    CLEANUP_PENDING_PROGRESS
                },
                Ordering::Relaxed,
            );
            let message = if let Some(archive) = outcome.archived_directory {
                let message = gui::retained_files_message(&options.language, &archive);
                push_log(&message);
                message
            } else if outcome.finished {
                gui::status_text(&options.language, true).to_owned()
            } else {
                outcome.failure.unwrap_or_default()
            };
            Ok((outcome.succeeded, message, serde_json::Value::Null))
        }
        "build" | "build_continue" | "build_restart" => {
            if cancellation_requested() {
                *cancelled = true;
                return Err("Build cancelled before startup".into());
            }
            // Recovery policy stays a GUI decision; the shared sequence owns
            // the prepare -> build -> verify -> finish stages and percentages.
            let restart = match action {
                "build_continue" => Some(false),
                "build_restart" => Some(true),
                _ => None,
            };
            let options = options.begin_task(restart, false)?;
            let mut forward = Forward::stage(0, PROGRESS_TOTAL).with_source_display(&options);
            let outcome = gui::run_command(&options, &mut forward);
            *cancelled = outcome.cancelled;
            if outcome.succeeded {
                // Pending SAF delivery is not a finished task yet.
                DONE.store(
                    if outcome.pending_delivery {
                        DELIVERY_PENDING_PROGRESS
                    } else {
                        PROGRESS_TOTAL
                    },
                    Ordering::Relaxed,
                );
            }
            let mut diagnostics = outcome.diagnostics;
            for item in &mut diagnostics {
                if item.is_object() {
                    item["Severity"] = dvda_core::diagnostic::severity(item).into();
                }
            }
            let message = outcome.failure.unwrap_or_else(|| {
                gui::status_text(&options.language, outcome.succeeded).to_owned()
            });
            *delivery_directory = outcome.delivery_directory;
            Ok((outcome.succeeded, message, diagnostics.into()))
        }
        _ => unreachable!("profile action was validated during admission"),
    }
}

fn run_admitted_profile(profile_json: String, action: &str, is_build: bool) -> String {
    // Start from empty bridge state. Clearing after the profile is loaded let the
    // GUI poller read the previous run's errors for a moment, which showed a
    // short-lived error flash at task start.
    begin_log(is_build);
    if let Ok(mut text) = TEXT.lock() {
        text.clear();
    }
    DONE.store(0, Ordering::Relaxed);
    TOTAL.store(PROGRESS_TOTAL, Ordering::Relaxed);
    // A failure before the native pipeline starts must never leave the task
    // panel without a log line.
    push_log(&format!("[bridge] action={action}"));
    if is_build && cancellation_requested() {
        let message = "Build cancelled before startup";
        push_log(message);
        return task_outcome_with_log(
            false,
            true,
            message,
            &serde_json::Value::Null,
            &task_log(),
            None,
        );
    }
    let profile_json = with_android_menu_runtime(profile_json);
    let profile = match TemporaryProfile::create(&profile_json) {
        Ok(path) => path,
        Err(error) => {
            push_log(&format!("[bridge] {error}"));
            return task_outcome_with_log(
                false,
                false,
                &error,
                &serde_json::Value::Null,
                &task_log(),
                None,
            );
        }
    };
    let started = std::time::Instant::now();
    let mut delivery_directory: Option<PathBuf> = None;
    let mut source: Option<(PathBuf, PathBuf)> = None;
    let mut cancelled = false;
    let result = execute_admitted_action(
        &profile.0,
        action,
        &mut delivery_directory,
        &mut source,
        &mut cancelled,
    );
    let elapsed = started.elapsed();
    // Visible stage timing: the Windows client shows the same numbers in its log
    // and both platforms must be comparable when reporting speed.
    push_log(&format!(
        "[bridge] {action} finished in {:.1} s",
        elapsed.as_secs_f64()
    ));
    let (ok, mut message, mut diagnostics, delivery) = match result {
        Ok((ok, message, diagnostics)) => (ok, message, diagnostics, delivery_directory.as_deref()),
        Err(error) => (false, error, serde_json::Value::Null, None),
    };
    if let Some((actual, display)) = &source {
        message = dvda_core::gui::display_product_message(actual, Some(display), &message);
        map_display_paths(&mut diagnostics, actual, display);
    }
    task_outcome_with_log(ok, cancelled, &message, &diagnostics, &task_log(), delivery)
}

#[frb(sync)]
pub fn cancel() {
    TASK_STATE.fetch_or(CANCEL_REQUESTED, Ordering::Release);
}

/// One formatted log view. Formatting and classification happen in the
/// shared `dvda_core::log_view` module so every GUI shows the same lines.
pub struct FormattedLog {
    pub text: String,
    pub problem_text: String,
    pub problems: u64,
}

/// One profile validation problem; the GUI localizes `code`.
pub struct ProfileIssue {
    pub key: String,
    pub code: String,
}

/// Localized text for a profile validation issue code.
#[frb(sync)]
#[must_use]
pub fn profile_issue_message(language: String, code: String) -> String {
    dvda_core::profile::issue_message(&language, &code)
}

/// Schema defaults and allowed values shared with the desktop shell.
#[frb(sync)]
#[must_use]
pub fn profile_options() -> String {
    dvda_core::profile::gui_options().to_string()
}

/// Shared capacity rule: combo index plus optional custom byte count.
#[frb(sync)]
#[must_use]
pub fn profile_disc_bytes(capacity: i64, custom_bytes: String) -> i64 {
    let custom = dvda_core::profile::parse_integer(&custom_bytes);
    dvda_core::profile::disc_bytes(capacity, custom)
}

/// Shared profile validation. LPCM 20-bit is reported, never rewritten.
#[frb(sync)]
#[must_use]
pub fn profile_validate(values_json: String, for_task: bool) -> Vec<ProfileIssue> {
    let Ok(values) =
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&values_json)
    else {
        return vec![ProfileIssue {
            key: "profile".into(),
            code: "invalid_json".into(),
        }];
    };
    dvda_core::profile::validate_values(&values, for_task)
        .into_iter()
        .map(|issue| ProfileIssue {
            key: issue.key.to_owned(),
            code: issue.code.to_owned(),
        })
        .collect()
}

/// Formats a single raw progress or log line with the shared Rust rules.
#[frb(sync)]
#[must_use]
pub fn format_line(language: String, text: String) -> String {
    dvda_core::log_view::render_line(&language, &text)
}

/// Formats a whole task log for the Flutter GUI and counts problem lines.
#[frb(sync)]
#[must_use]
pub fn format_log(language: String, log: String) -> FormattedLog {
    let formatted = dvda_core::log_view::format_log(&language, &log);
    FormattedLog {
        text: formatted.text,
        problem_text: formatted.problem_text,
        problems: formatted.problems,
    }
}

#[frb(sync)]
#[must_use]
pub fn progress_snapshot(last_revision: u64) -> ProgressSnapshot {
    // Clone just the new event handles under the lock. Joining and FRB
    // serialization run after the producer can already append again.
    let (log_revision, log_session, log_reset, entries) = history().since(last_revision);
    ProgressSnapshot {
        done: DONE.load(Ordering::Relaxed),
        total: TOTAL.load(Ordering::Relaxed),
        text: TEXT
            .lock()
            .map_or_else(|_| String::new(), |slot| slot.clone()),
        log: entries.join("\n"),
        log_revision,
        log_reset,
        log_session,
    }
}

/// Read raw messages only on explicit export, including progress and encoder output.
///
/// # Errors
/// Returns an error when this task's history is no longer available.
#[frb]
pub fn export_log(session: u64) -> Result<String, String> {
    raw_task_log(session)
}

/// Match an already localized block of text using shared log search rules.
#[frb(sync)]
#[must_use]
pub fn filter_log(text: String, query: String) -> String {
    dvda_core::log_view::filter_log(&text, &query)
}

/// An available package for the installed Android edition.
pub struct AndroidUpdate {
    pub version: String,
    pub download_url: String,
}

/// Ordered release API endpoints shared with the desktop client.
#[frb(sync)]
#[must_use]
pub fn update_release_api_urls() -> Vec<String> {
    dvda_core::updates::RELEASE_API_URLS
        .iter()
        .map(|url| (*url).to_owned())
        .collect()
}

/// Expand an Android release APK download URL into the ordered fallback chain.
///
/// # Errors
/// Returns an error when the URL is not a pinned Android update download URL.
#[frb(sync)]
pub fn update_download_urls(download_url: String) -> Result<Vec<String>, String> {
    dvda_core::updates::download_urls_for(&download_url)
        .filter(|_| download_url.ends_with("-android-arm64.apk"))
        .ok_or_else(|| "Invalid Android update download URL".to_owned())
}

/// Validates the fetched release and returns zero or one Android ARM64 package.
///
/// # Errors
/// Returns an error if the version, release payload, or asset URL is invalid.
#[frb(sync)]
pub fn select_update(
    current_version: String,
    release_json: String,
) -> Result<Vec<AndroidUpdate>, String> {
    use dvda_core::updates::{select_update as select_release, Platform};

    select_release(&current_version, &release_json, Platform::AndroidArm64)
        .map(|update| {
            update
                .into_iter()
                .map(|item| AndroidUpdate {
                    version: item.version,
                    download_url: item.download_url,
                })
                .collect()
        })
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bridge progress state is process-global; serialize tests touching it.
    static API_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn bridge_exposes_update_endpoint_chains_in_priority_order() {
        const FILE: &str = "DVD-Audio-Maker-v1.3-android-arm64.apk";
        assert_eq!(
            update_release_api_urls(),
            vec![
                "https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest"
                    .to_owned(),
                "https://gh-proxy.com/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest"
                    .to_owned(),
                "https://gh-proxy.org/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest"
                    .to_owned(),
                "https://dvda.maphymistry.com/releases/latest".to_owned(),
            ]
        );

        let expected_download_urls = vec![
            format!("https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{FILE}"),
            format!(
                "https://gh-proxy.com/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{FILE}"
            ),
            format!(
                "https://gh-proxy.org/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{FILE}"
            ),
            format!("https://dvda.maphymistry.com/releases/download/v1.3/{FILE}"),
        ];
        for root in [
            "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/",
            "https://dvda.maphymistry.com/releases/download/",
        ] {
            let input = format!("{root}v1.3/{FILE}");
            assert_eq!(
                update_download_urls(input),
                Ok(expected_download_urls.clone())
            );
        }
        for rejected in [
            "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://github.com.evil.invalid/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk",
            "https://user@github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk",
            "http://dvda.maphymistry.com/releases/download/v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk",
        ] {
            assert_eq!(
                update_download_urls(rejected.to_owned()),
                Err("Invalid Android update download URL".to_owned())
            );
        }
    }

    #[test]
    fn bridge_checks_installed_version_and_only_returns_android_assets() {
        const FILE: &str = "DVD-Audio-Maker-v1.3-android-arm64.apk";
        const CANONICAL: &str = "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk";
        for link in [
            CANONICAL,
            "https://dvda.maphymistry.com/releases/download/v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk",
        ] {
            let metadata = serde_json::json!({
                "tag_name": "v1.3", "draft": false, "prerelease": false,
                "assets": [{
                    "name": FILE,
                    "state": "uploaded", "browser_download_url": link,
                }],
            });
            let results = select_update("1.2.0".into(), metadata.to_string()).unwrap();
            assert_eq!(results.len(), 1);
            let result = &results[0];
            assert_eq!(result.version, "v1.3");
            assert_eq!(result.download_url, CANONICAL);
            assert_eq!(
                select_update("1.3.0".into(), metadata.to_string())
                    .unwrap()
                    .len(),
                0
            );
            assert!(select_update("1.2.0".into(), "invalid data".into()).is_err());
        }
    }

    #[test]
    fn bridge_profile_uses_the_supplied_app_private_build_directory() {
        let root = std::env::temp_dir().join(format!(
            "dvda-android-path-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let build = root.join("files").join("build");
        let profile = serde_json::json!({"Values":{"DVDA_BUILD_DIR":build}});
        let _guard = API_TEST_LOCK.lock().unwrap();
        let profile = TemporaryProfile::create(&profile.to_string()).unwrap();
        let path = profile.0.clone();
        assert!(path.starts_with(build.join(".bridge").canonicalize().unwrap()));
        assert_eq!(
            path.extension().and_then(|value| value.to_str()),
            Some("json")
        );
        assert!(path.is_file());
        drop(profile);
        assert!(!path.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bridge_profile_rules_are_shared_and_lpcm_20_is_an_error() {
        assert_eq!(
            profile_disc_bytes(0, String::new()),
            dvda_core::profile::DVD5_BYTES
        );
        assert_eq!(
            profile_disc_bytes(1, String::new()),
            dvda_core::profile::DVD9_BYTES
        );
        assert_eq!(profile_disc_bytes(2, "1234".into()), 1234);
        let values = serde_json::json!({
            "DVDA_MLP_SOURCE": "lpcm",
            "DVDA_MLP_SAMPLE_RATE": "48000",
            "DVDA_MLP_BITS": "20",
        })
        .to_string();
        let issues = profile_validate(values, true);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].key, "DVDA_MLP_BITS");
        assert_eq!(issues[0].code, "invalid_bits");
        let options: serde_json::Value = serde_json::from_str(&profile_options()).unwrap();
        assert_eq!(options["capacity"]["dvd5"], dvda_core::profile::DVD5_BYTES);
    }

    #[test]
    fn profile_validate_reports_invalid_json() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let issues = profile_validate("{not json".into(), false);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].key, "profile");
        assert_eq!(issues[0].code, "invalid_json");
    }

    #[test]
    fn progress_snapshot_skips_unchanged_log_and_advances_revision() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        clear_log();
        push_log("[error] first line");
        push_log("[error] second line");

        let first = progress_snapshot(0);
        assert!(first.log_revision > 0);
        assert!(first.log.contains("first line") && first.log.contains("second line"));

        // Polling again with the same revision must skip joining and return an empty delta.
        let unchanged = progress_snapshot(first.log_revision);
        assert_eq!(unchanged.log_revision, first.log_revision);
        assert_eq!(unchanged.log, "");

        // Appending a new line must advance the revision and return the updated log.
        push_log("[error] third line");
        let updated = progress_snapshot(first.log_revision);
        assert!(updated.log_revision > first.log_revision);
        assert_eq!(updated.log, "[error] third line");
        assert!(!updated.log_reset);
        assert!(first.log_reset);
        assert_eq!(updated.log_session, first.log_session);

        // Starting a new profile run clears the ring and still advances the revision monotonically.
        let _ = run_profile("not-a-profile".into(), "discard".into());
        let reset = progress_snapshot(updated.log_revision);
        assert!(reset.log_revision > updated.log_revision);
        assert!(!reset.log.contains("third line"));
        assert!(reset.log_reset);
        assert_ne!(reset.log_session, first.log_session);
    }

    #[test]
    fn concurrent_deltas_preserve_long_unicode_history_in_order() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        clear_log();
        let writer = std::thread::spawn(|| {
            for i in 0..10_000 {
                push_log(&format!("[build] 音轨 🎵 {i}"));
            }
        });
        let mut revision = 0;
        let mut rows = Vec::new();
        loop {
            let done = writer.is_finished();
            let packet = progress_snapshot(revision);
            assert_eq!(packet.log_reset, revision == 0);
            revision = packet.log_revision;
            rows.extend(packet.log.lines().map(str::to_owned));
            if done {
                break;
            }
            std::thread::yield_now();
        }
        writer.join().unwrap();
        assert_eq!(rows.len(), 10_000);
        for (i, line) in rows.iter().enumerate() {
            assert_eq!(line, &format!("[build] 音轨 🎵 {i}"));
        }
        let unchanged = progress_snapshot(revision);
        assert_eq!(unchanged.log, "");
        assert_eq!(export_log(unchanged.log_session).unwrap(), rows.join("\n"));
        assert_eq!(
            filter_log(rows.join("\n"), " 音轨 🎵 9999 ".into()),
            rows[9999]
        );
    }

    #[test]
    fn log_delta_preserves_whole_events_and_export_survives_delivery() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        clear_log();
        push_log("[bridge] start");
        let first = progress_snapshot(0);
        push_log("out_time_us=12");
        assert_eq!(progress_snapshot(first.log_revision).log, "");
        let issue = "[FAIL] test\n    音轨 🎵\n    rest";
        push_log(issue);
        let next = progress_snapshot(first.log_revision);
        assert_eq!(next.log, issue);
        let full = format!("[bridge] start\nout_time_us=12\n{issue}");
        assert_eq!(export_log(next.log_session).unwrap(), full);
        begin_log(false);
        push_log("[bridge] finish_delivery");
        assert_eq!(export_log(next.log_session).unwrap(), full);
        clear_log();
        let reset = progress_snapshot(next.log_revision);
        assert!(reset.log_reset);
        assert_eq!(reset.log, "");
        assert!(export_log(next.log_session).is_err());
    }

    #[test]
    fn format_line_renders_single_structured_event_and_hides_noise() {
        let event = format!(
            "{} {}",
            dvda_core::task_log::PREFIX,
            serde_json::json!({
                "Action": "disc_plan",
                "Current": 1,
                "Total": 2,
                "Name": "",
                "Detail": "",
                "Warning": false
            })
        );
        let rendered = format_line("zh-CN".into(), event);
        assert!(rendered.contains("分盘规划完成"), "{rendered}");
        assert!(!rendered.contains("\"Action\""), "{rendered}");
        assert_eq!(format_line("zh-CN".into(), "out_time_us=99".into()), "");
    }

    #[test]
    fn bridge_progress_text_keeps_the_whole_structured_event() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let event = format!(
            "{} {}",
            dvda_core::task_log::PREFIX,
            serde_json::json!({
                "Action": "disc_plan",
                "Current": 2,
                "Total": 149,
                "Name": "",
                "Detail": "",
                "Warning": false
            })
        );
        assert!(event.len() > 80);
        set_text(&event);
        let snapshot = progress_snapshot(0);
        assert_eq!(snapshot.text, event);
        let formatted = dvda_core::log_view::format_log("zh-CN", &snapshot.text);
        assert!(
            formatted.text.contains("分盘规划完成"),
            "{}",
            formatted.text
        );
        assert!(!formatted.text.contains("\"Action\""), "{}", formatted.text);
    }

    fn outcome_log(payload: &str) -> (serde_json::Value, String) {
        let value: serde_json::Value = serde_json::from_str(payload).unwrap();
        let log = value["Log"].as_str().unwrap_or_default().to_owned();
        (value, log)
    }

    #[test]
    fn bridge_log_ring_filters_noise_but_keeps_errors_and_structured_events() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        clear_log();
        let mut forward = Forward::stage(0, PROGRESS_TOTAL);
        forward.emit(1, "out_time_us=123");
        forward.emit(1, "[space] C:/tmp");
        forward.emit(2, "[error] decoder failed");
        forward.emit(
            1,
            r#"[TASK] {"Action":"disc_plan","Current":2,"Total":149,"Name":"","Detail":""}"#,
        );
        let snapshot = progress_snapshot(0);
        assert!(!snapshot.log.contains("out_time_us"), "{}", snapshot.log);
        // Capacity warnings stay in the bridge ring; the shared formatter renders
        // them instead of dropping them.
        assert!(snapshot.log.contains("[space]"), "{}", snapshot.log);
        assert!(
            snapshot.log.contains("[error] decoder failed"),
            "{}",
            snapshot.log
        );
        assert!(snapshot.log.contains("disc_plan"), "{}", snapshot.log);
        // The structured event reaches the detailed log but the GUI formatter
        // turns it into readable text, never raw JSON.
        let formatted = format_log("zh-CN".into(), snapshot.log);
        assert!(
            formatted.text.contains("分盘规划完成"),
            "{}",
            formatted.text
        );
        assert!(!formatted.text.contains("\"Action\""), "{}", formatted.text);
    }

    #[test]
    fn bridge_log_retains_full_history_and_skips_progress_and_finalized_json() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        clear_log();
        set_text("");
        let mut forward = Forward::stage(0, PROGRESS_TOTAL);
        for index in 0..400 {
            forward.emit(1, &format!("[build] step {index}"));
        }
        let progress = r#"{"Kind":"PcmProgress","Name":"song.flac","Value":60}"#;
        let finalized = r#"{"Kind":"Finalized","Track":0,"Name":"song.flac","Value":null}"#;
        forward.emit(5, progress);
        forward.emit(5, finalized);

        let snapshot = progress_snapshot(0);
        assert!(snapshot.log.contains("[build] step 0"), "{}", snapshot.log);
        assert!(
            snapshot.log.contains("[build] step 399"),
            "{}",
            snapshot.log
        );
        assert!(!snapshot.log.contains("PcmProgress"), "{}", snapshot.log);
        assert!(!snapshot.log.contains("Finalized"), "{}", snapshot.log);
        assert_eq!(snapshot.text, progress);

        forward.emit(1, "[menu-cover] background 2/4 Album");
        assert_eq!(
            progress_snapshot(0).text,
            "[menu-cover] background 2/4 Album"
        );
        forward.emit(1, "[menu] Authoring 31 menu page(s)");
        assert_eq!(
            progress_snapshot(0).text,
            "[menu] Authoring 31 menu page(s)"
        );
        forward.emit(1, "out_time_us=500000");
        assert_eq!(
            progress_snapshot(0).text,
            "[menu] Authoring 31 menu page(s)"
        );
    }

    #[test]
    fn bridge_state_resets_before_the_previous_error_can_flash() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        // An invalid profile leaves an error in the task log.
        let first = run_profile("not-a-profile".into(), "discard".into());
        let (first_value, first_log) = outcome_log(&first);
        assert_eq!(first_value["Ok"], false);
        assert!(!first_log.trim().is_empty(), "{first}");
        set_text("[TASK] stale-progress");

        // Second run must start from empty state: no stale error or progress.
        let root = std::env::temp_dir().join(format!(
            "dvda-bridge-reset-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let profile = serde_json::json!({
            "Version": 1,
            "Language": "en",
            "Values": {
                "DVDA_SRC": root.join("src"),
                "DVDA_FINAL_DIR": root.join("final"),
                "DVDA_BUILD_DIR": root.join("build")
            }
        })
        .to_string();
        let second = run_profile(profile, "discard".into());
        let (second_value, second_log) = outcome_log(&second);
        assert_eq!(second_value["Ok"], true, "{second}");
        assert!(second_log.contains("[bridge] action=discard"), "{second}");
        assert!(
            !second_log.contains("not-a-profile"),
            "stale log leaked: {second}"
        );
        assert!(!second_log.contains("stale-progress"), "{second}");
        let snapshot = progress_snapshot(0);
        assert!(
            !snapshot.text.contains("stale-progress"),
            "{}",
            snapshot.text
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn status_reads_unfinished_task_without_changing_active_build_state() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let _build = ProfileRun::admit(true).unwrap();
        let root = std::env::temp_dir().join(format!(
            "dvda-android-status-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let build = root.join("build");
        let task = build.join("unfinished-task");
        fs::create_dir_all(&task).unwrap();
        fs::write(task.join(".owner"), b"dvda-task-v1").unwrap();
        let profile = serde_json::json!({
            "Version": 1,
            "Language": "en",
            "Values": {"DVDA_BUILD_DIR": build},
        })
        .to_string();
        push_log("[bridge] active build log");
        set_text("active build progress");
        DONE.store(37, Ordering::Relaxed);
        TOTAL.store(97, Ordering::Relaxed);
        let state = TASK_STATE.load(Ordering::Relaxed);
        let before = progress_snapshot(0);

        let payload = std::thread::spawn(move || run_profile(profile, "status".into()))
            .join()
            .unwrap();
        let (value, log) = outcome_log(&payload);
        assert_eq!(value["Ok"], true, "{payload}");
        assert_eq!(log, "");
        assert_eq!(value["ProgressDone"], 0);
        assert_eq!(value["ProgressTotal"], PROGRESS_TOTAL);
        let status: serde_json::Value =
            serde_json::from_str(value["Message"].as_str().unwrap()).unwrap();
        assert_eq!(status["Unfinished"], true);
        assert!(fs::read_dir(build.join(".bridge"))
            .unwrap()
            .next()
            .is_none());

        let failed = run_profile("not-a-profile".into(), "status".into());
        let (value, log) = outcome_log(&failed);
        assert_eq!(value["Ok"], false, "{failed}");
        assert_eq!(log, "");
        let after = progress_snapshot(0);
        assert_eq!(after.log, before.log);
        assert_eq!(after.log_revision, before.log_revision);
        assert_eq!(after.text, before.text);
        assert_eq!(after.done, before.done);
        assert_eq!(after.total, before.total);
        assert_eq!(TASK_STATE.load(Ordering::Relaxed), state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn readonly_status_runs_while_task_is_active_without_clearing_state() {
        const SENTINEL: &str = "[bridge] active task sentinel";
        const PROGRESS_DONE: u64 = 37;

        let _guard = API_TEST_LOCK.lock().unwrap();
        let _active = ProfileRun::admit(true).unwrap();
        let root = std::env::temp_dir().join(format!(
            "dvda-android-empty-status-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let build = root.join("build");
        let profile_json = serde_json::json!({
            "Version": 1,
            "Language": "en",
            "Values": {"DVDA_BUILD_DIR": build},
        })
        .to_string();

        let previous_root = PRIVATE_ROOT
            .lock()
            .unwrap()
            .replace(root.canonicalize().unwrap());
        let previous_log = std::mem::take(&mut *LOG.lock().unwrap());
        push_log(SENTINEL);
        let previous_done = DONE.swap(PROGRESS_DONE, Ordering::Relaxed);

        let payload = run_profile(profile_json, "status".into());

        let done = DONE.swap(previous_done, Ordering::Relaxed);
        let log = std::mem::replace(&mut *LOG.lock().unwrap(), previous_log);
        *PRIVATE_ROOT.lock().unwrap() = previous_root;
        fs::remove_dir_all(root).unwrap();

        let (value, _) = outcome_log(&payload);
        assert_eq!(value["Ok"], true, "{payload}");
        let status: serde_json::Value =
            serde_json::from_str(value["Message"].as_str().unwrap()).unwrap();
        assert_eq!(status["Ok"], true);
        assert_eq!(status["Unfinished"], false);
        assert!(log.visible.iter().any(|line| line.as_ref() == SENTINEL));
        assert_eq!(done, PROGRESS_DONE);
    }

    #[test]
    fn mutating_actions_are_rejected_while_task_is_active() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let _active = ProfileRun::admit(true).unwrap();
        for action in [
            "discard",
            "build",
            "build_continue",
            "build_restart",
            "finish_delivery",
        ] {
            let payload = run_profile("not-a-profile".into(), action.into());
            let (value, _) = outcome_log(&payload);
            assert_eq!(value["Ok"], false, "{payload}");
            assert_eq!(
                value["Message"],
                "Another profile action is already running"
            );
        }
    }

    #[test]
    fn unknown_profile_action_is_rejected() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let payload = run_profile("{}".into(), "bogus_action".into());
        let (value, _) = outcome_log(&payload);
        assert_eq!(value["Ok"], false, "{payload}");
        assert!(value["Message"]
            .as_str()
            .unwrap()
            .contains("Unknown profile action"));
    }

    #[test]
    fn failed_build_never_offers_a_delivery_directory() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let root = std::env::temp_dir().join(format!(
            "dvda-android-no-delivery-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let profile = serde_json::json!({
            "Version": 1,
            "Language": "en",
            "Values": {
                "DVDA_SRC": root.join("missing-source"),
                "DVDA_FINAL_DIR": "",
                "DVDA_BUILD_DIR": root.join("build"),
            }
        })
        .to_string();
        let payload = run_profile(profile, "build".into());
        let value: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(value["Ok"], false, "{payload}");
        assert!(value["FinalDirectory"].is_null(), "{payload}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn finish_delivery_removes_the_unfinished_task_through_the_shared_workspace() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let root = std::env::temp_dir().join(format!(
            "dvda-android-finish-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let build = root.join("build");
        let task = build.join("unfinished-task");
        std::fs::create_dir_all(task.join("deliver")).unwrap();
        std::fs::write(task.join(".owner"), b"dvda-task-v1").unwrap();
        std::fs::write(task.join("deliver/disc_1.iso"), b"product").unwrap();
        std::fs::write(
            task.join("task-options.json"),
            serde_json::json!({"values": {}, "profile": {}}).to_string(),
        )
        .unwrap();
        let profile = serde_json::json!({
            "Version": 1,
            "Language": "en",
            "Values": {
                "DVDA_FINAL_DIR": "",
                "DVDA_BUILD_DIR": build,
            }
        })
        .to_string();
        let payload = run_profile(profile, "finish_delivery".into());
        let value: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(value["Ok"], true, "{payload}");
        assert!(
            !task.exists(),
            "shared finish must remove the task workspace"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn bridge_log_formatting_uses_the_shared_rules() {
        let log = [
            "out_time_us=1",
            "[error] decode failed",
            r#"[TASK] {"Action":"brand_new_stage","Current":1,"Total":2,"Name":"t.flac","Detail":""}"#,
        ]
        .join("\n");
        let formatted = format_log("en".into(), log);
        assert_eq!(formatted.problems, 1);
        assert!(!formatted.text.contains("out_time_us"));
        assert!(
            formatted.text.contains("brand_new_stage 1/2"),
            "{}",
            formatted.text
        );
        assert!(formatted.text.contains("[error] decode failed"));
        assert!(formatted.problem_text.contains("[error] decode failed"));
    }

    #[test]
    fn bridge_unknown_task_actions_are_never_dropped() {
        let raw = r#"[TASK] {"Action":"future_step","Current":3,"Total":7,"Name":"","Detail":""}"#;
        let formatted = format_log("zh-CN".into(), raw.into());
        assert_eq!(formatted.text, "future_step 3/7");
    }

    #[test]
    fn source_mirror_paths_are_replaced_by_the_user_display() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        clear_log();
        let root = std::env::temp_dir().join(format!(
            "dvda-android-source-display-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let build = root.join("files/build");
        let mirror = root.join("files/saf-mirror/key");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::create_dir_all(&mirror).unwrap();
        let profile = root.join("profile.json");
        std::fs::write(
            &profile,
            serde_json::json!({
                "Version": 1,
                "Language": "en",
                "Values": {
                    "DVDA_SRC": mirror,
                    "DVDA_SRC_DISPLAY_DIR": "/sdcard/Music",
                    "DVDA_BUILD_DIR": build,
                    "DVDA_FINAL_DIR": "",
                }
            })
            .to_string(),
        )
        .unwrap();
        let options = AppOptions::load(Some(&profile)).unwrap();
        let mut forward = Forward::stage(0, PROGRESS_TOTAL).with_source_display(&options);
        let source_path = mirror.join("a.flac");
        forward.emit(1, &format!("源文件不存在: {}", source_path.display()));
        let log = task_log();
        // Host Windows uses backslashes in the remaining relative component.
        assert!(log.contains("/sdcard/Music"), "{log}");
        assert!(log.contains("a.flac"), "{log}");
        assert!(!log.contains("saf-mirror"), "{log}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_source_root_never_rewrites_log_text() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        clear_log();
        let root = std::env::temp_dir().join(format!(
            "dvda-android-empty-source-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let build = root.join("files/build");
        std::fs::create_dir_all(&build).unwrap();
        let profile = root.join("profile.json");
        std::fs::write(
            &profile,
            serde_json::json!({
                "Version": 1,
                "Language": "en",
                "Values": {
                    "DVDA_SRC": "",
                    "DVDA_SRC_DISPLAY_DIR": "/sdcard/Music",
                    "DVDA_BUILD_DIR": build,
                    "DVDA_FINAL_DIR": "",
                }
            })
            .to_string(),
        )
        .unwrap();
        let options = AppOptions::load(Some(&profile)).unwrap();
        let mut forward = Forward::stage(0, PROGRESS_TOTAL).with_source_display(&options);
        let message = "SOURCE_MISSING: relative/path.flac";
        forward.emit(1, message);
        let log = task_log();
        assert_eq!(log, message);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bridge_profile_rejects_a_missing_build_directory() {
        let error = bridge_directory("{\"Values\":{}}").unwrap_err();
        assert!(error.contains("DVDA_BUILD_DIR"));
    }

    #[test]
    fn bridge_profiles_are_anchored_to_the_installed_private_root() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let root = std::env::temp_dir().join(format!("dvda-private-root-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let private_root = fs::canonicalize(&root).unwrap();
        let previous_root = PRIVATE_ROOT.lock().unwrap().replace(private_root.clone());
        let resolve = |build: &Path| {
            let profile = serde_json::json!({"Values": {"DVDA_BUILD_DIR": build}});
            bridge_directory(&profile.to_string())
        };
        let inside = resolve(&root.join("build"));
        let outside = resolve(&root.with_extension("outside").join("build"));
        *PRIVATE_ROOT.lock().unwrap() = previous_root;
        fs::remove_dir(root).unwrap();

        assert_eq!(inside.unwrap(), private_root.join("build").join(".bridge"));
        assert!(outside
            .unwrap_err()
            .contains("inside the app-private directory"));
    }

    #[test]
    #[ignore = "requires the actual encoded menu font, DVDA_TEST_ANDROID_FONT_XZ"]
    fn xz_menu_font_install_preserves_ttc_and_rejects_corruption() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let previous_root = PRIVATE_ROOT.lock().unwrap().clone();
        let root = std::env::temp_dir().join(format!("dvda-xz-font-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let files = root.to_string_lossy().into_owned();
        let asset = std::fs::read(std::env::var_os("DVDA_TEST_ANDROID_FONT_XZ").unwrap()).unwrap();
        let installed = install_runtime_font(files.clone(), "1".into(), asset.clone()).unwrap();
        let original = std::fs::read(&installed).unwrap();
        assert_eq!(original.len(), 14_251_880);
        assert_eq!(&original[..4], b"ttcf");
        assert_eq!(
            install_runtime_font(files.clone(), "1".into(), Vec::new()).unwrap(),
            installed
        );
        let mut bad = asset;
        bad.pop();
        assert!(install_runtime_font(files, "2".into(), bad).is_err());
        assert_eq!(std::fs::read(installed).unwrap(), original);
        *PRIVATE_ROOT.lock().unwrap() = previous_root;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn clean_install_menu_font_runtime_is_derived_from_build_directory() {
        let _guard = API_TEST_LOCK.lock().unwrap();
        let root = std::env::temp_dir().join(format!(
            "dvda-android-font-runtime-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let files = root.join("files");
        let build = files.join("build");
        let runtime = files.join("runtime");
        let fonts = runtime.join("fonts");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::create_dir_all(&fonts).unwrap();
        // The Android shell extracts the packaged TTC here before any task.
        std::fs::write(fonts.join("DvdaNotoCJK-Regular.ttc"), b"font").unwrap();
        assert_eq!(
            android_menu_runtime_directory(&build),
            Some(runtime.clone())
        );

        let source = files.join("source");
        std::fs::create_dir_all(&source).unwrap();
        let profile = root.join("profile.json");
        let profile_json = serde_json::json!({
            "Version": 1,
            "Language": "en",
            "Values": {
                "DVDA_SRC": source,
                "DVDA_BUILD_DIR": build,
                "DVDA_FINAL_DIR": files.join("output"),
                // Only menu-enabled builds resolve the explicit runtime path.
                "DVDA_MENU": "on",
            }
        })
        .to_string();
        std::fs::write(&profile, with_android_menu_runtime(profile_json)).unwrap();
        let previous = std::env::var_os("DVDA_MENU_NATIVE_DIR");
        let options = AppOptions::load(Some(&profile)).unwrap();
        assert_eq!(
            options.text("MenuRuntimeDirectory"),
            runtime.to_string_lossy()
        );
        let job = options.build_job(true).unwrap();
        assert_eq!(job.menu_binary_directory, runtime);
        assert_eq!(std::env::var_os("DVDA_MENU_NATIVE_DIR"), previous);
        std::fs::remove_dir_all(root).unwrap();
    }
}
