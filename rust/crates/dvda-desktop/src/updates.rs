use std::{
    ffi::{OsStr, c_void},
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    mem,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use dvda_core::updates::{
    Platform, RELEASE_API_URLS, Sha256Hasher, Update, UpdateError, download_urls_for, select_update,
};

use crate::i18n::Lang;

const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_LOCATION: u32 = 33;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
const WINHTTP_OPTION_DISABLE_FEATURE: u32 = 63;
const WINHTTP_DISABLE_REDIRECTS: u32 = 2;
const ERROR_WINHTTP_TIMEOUT: u32 = 12_002;
const ERROR_INVALID_DATA: u32 = 13;
const WINHTTP_FLAG_ASYNC: u32 = 0x1000_0000;
const WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE: u32 = 0x0002_0000;
const WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE: u32 = 0x0004_0000;
const WINHTTP_CALLBACK_STATUS_READ_COMPLETE: u32 = 0x0008_0000;
const WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING: u32 = 0x0000_0800;
const WINHTTP_CALLBACK_STATUS_REQUEST_ERROR: u32 = 0x0020_0000;
const WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE: u32 = 0x0040_0000;
const WINHTTP_CALLBACK_FLAG_COMPLETIONS: u32 = WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING
    | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR;
const WINHTTP_OPTION_CONTEXT_VALUE: u32 = 45;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_CANCELLED: u32 = WAIT_OBJECT_0 + 1;
const WAIT_TIMEOUT: u32 = 258;
const FORMAT_MESSAGE_FROM_HMODULE: u32 = 0x0000_0800;
const FORMAT_MESSAGE_IGNORE_INSERTS: u32 = 0x0000_0200;
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_HEADER_BYTES: u32 = 16 * 1024;
const READ_BUFFER_BYTES: usize = 64 * 1024;
const MIN_EXECUTABLE_BYTES: u64 = 64 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_mins(15);
const DOWNLOAD_OPERATION_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const CLEANUP_ATTEMPTS: u32 = 20;
const CLEANUP_RETRY_DELAY: Duration = Duration::from_millis(250);
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
const MAX_GITHUB_REDIRECTS: u8 = 2;
const CHECK_ATTEMPT_BUDGETS: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(6),
    Duration::from_secs(6),
    Duration::from_secs(10),
];
const DOWNLOAD_TIER_TIMEOUTS: [Duration; 4] = [
    Duration::from_secs(8),
    Duration::from_secs(10),
    Duration::from_secs(10),
    Duration::from_secs(15),
];
pub(crate) const CHECK_TIMEOUT: Duration = Duration::from_secs(27);
const PRODUCT_VERSION: &str = env!("DVDA_DESKTOP_PRODUCT_VERSION");

pub(crate) fn update_version() -> &'static str {
    PRODUCT_VERSION.trim().trim_start_matches(['v', 'V'])
}

pub(crate) fn display_version() -> String {
    format!("v{}", update_version())
}

#[derive(Debug)]
pub(crate) enum DownloadEvent {
    Progress { downloaded: u64, total: Option<u64> },
    Verifying,
    Finished(Result<DownloadOutcome, UpdateDownloadError>),
}

#[derive(Debug)]
pub(crate) enum DownloadOutcome {
    ReadyToRestart(StagedExecutable),
    SavedReadOnly(TempFileGuard),
}

#[derive(Debug)]
pub(crate) struct StagedExecutable {
    pub(crate) file: TempFileGuard,
    pub(crate) target_exe: PathBuf,
    pub(crate) filename: String,
    pub(crate) version: String,
    pub(crate) sha256: String,
}

pub(crate) enum ApplyOutcome {
    Relaunched,
    SavedReadOnly(TempFileGuard),
}

/// Waitable cancellation shared by the update UI and its background worker.
/// The manual-reset event avoids periodic polling while a `WinHTTP` operation
/// is in flight, including when cancellation happens before the wait begins.
#[derive(Clone)]
pub(crate) struct CancelSignal {
    inner: Arc<CancelState>,
}

struct CancelState {
    requested: AtomicBool,
    event: OwnedHandle,
}

fn create_event(manual_reset: i32) -> io::Result<OwnedHandle> {
    // SAFETY: null attributes and name request an unnamed event; `manual_reset`
    // is either 0 or 1 and the initial state is signaled false.
    let event = unsafe { CreateEventW(ptr::null(), manual_reset, 0, ptr::null()) };
    if event.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateEventW returned a new, non-null event handle owned here.
    Ok(unsafe { OwnedHandle::from_raw_handle(event) })
}

impl CancelSignal {
    pub(crate) fn new() -> std::io::Result<Self> {
        Ok(Self {
            inner: Arc::new(CancelState {
                requested: AtomicBool::new(false),
                event: create_event(1)?,
            }),
        })
    }

    pub(crate) fn cancel(&self) {
        self.inner.requested.store(true, Ordering::Release);
        // SAFETY: the cancel state owns a live manual-reset event handle.
        unsafe {
            SetEvent(self.inner.event.as_raw_handle());
        }
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.inner.requested.load(Ordering::Acquire)
    }

    fn event(&self) -> *mut c_void {
        self.inner.event.as_raw_handle()
    }
}

fn executable_backup_path(target_exe: &Path) -> PathBuf {
    let mut name = target_exe.as_os_str().to_os_string();
    name.push(".dvda-update.old");
    PathBuf::from(name)
}

fn executable_displaced_path(install_exe: &Path) -> PathBuf {
    let mut name = install_exe.as_os_str().to_os_string();
    name.push(".dvda-update.prev");
    PathBuf::from(name)
}

fn is_regular_update_file(metadata: &fs::Metadata) -> bool {
    let file_type = metadata.file_type();
    file_type.is_file()
        && !file_type.is_symlink()
        && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
}

fn regular_backup_path(target_exe: &Path) -> Option<PathBuf> {
    let backup = executable_backup_path(target_exe);
    let metadata = fs::symlink_metadata(&backup).ok()?;
    is_regular_update_file(&metadata).then_some(backup)
}

fn regular_displaced_path(target_exe: &Path) -> Option<PathBuf> {
    let displaced = executable_displaced_path(target_exe);
    let metadata = fs::symlink_metadata(&displaced).ok()?;
    is_regular_update_file(&metadata).then_some(displaced)
}

fn same_windows_filename(left: &Path, right: &Path) -> bool {
    left.parent() == right.parent()
        && left
            .file_name()
            .and_then(OsStr::to_str)
            .zip(right.file_name().and_then(OsStr::to_str))
            .is_some_and(|(left, right)| left.eq_ignore_ascii_case(right))
}

fn remove_file_with_retries(path: &Path, attempts: u32, delay: Duration) -> bool {
    let attempts = attempts.max(1);
    for attempt in 0..attempts {
        match fs::symlink_metadata(path) {
            Ok(metadata) if is_regular_update_file(&metadata) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return true,
            _ => return false,
        }
        match fs::remove_file(path) {
            Ok(()) => return true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return true,
            Err(_) if attempt + 1 < attempts => thread::sleep(delay),
            Err(_) => return false,
        }
    }
    false
}

/// Remove the previous executable once the replaced process has released its
/// image handle. This only touches a regular, non-reparse `.dvda-update.old` sibling.
pub(crate) fn cleanup_replaced_executable() {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let mut stale = Vec::new();
    if let Some(backup) = regular_backup_path(&current_exe) {
        stale.push(backup);
    }
    if let Some(displaced) = regular_displaced_path(&current_exe) {
        stale.push(displaced);
    }
    if stale.is_empty() {
        return;
    }
    let _ = thread::Builder::new()
        .name("update-cleanup".into())
        .spawn(move || {
            for path in stale {
                let _ = remove_file_with_retries(&path, CLEANUP_ATTEMPTS, CLEANUP_RETRY_DELAY);
            }
        });
}

fn remove_stale_backup(backup: &Path) -> Result<(), String> {
    match fs::symlink_metadata(backup) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not inspect update backup {}: {error}",
            backup.display()
        )),
        Ok(metadata) if !is_regular_update_file(&metadata) => Err(format!(
            "Cannot replace update backup {} because it is not a regular file",
            backup.display()
        )),
        Ok(_) => fs::remove_file(backup).map_err(|error| {
            format!(
                "Could not remove stale update backup {}: {error}",
                backup.display()
            )
        }),
    }
}

fn launch_detached_executable_with_args(
    target_exe: &Path,
    profile_arg: Option<&Path>,
    language_arg: Option<&str>,
) -> Result<(), String> {
    let mut command = Command::new(target_exe);
    if let Some(profile) = profile_arg {
        command.arg("--profile").arg(profile);
    }
    if let Some(language) = language_arg {
        command.arg("--language").arg(language);
    }
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map_err(|error| format!("Could not restart {}: {error}", target_exe.display()))?;
    drop(child);
    Ok(())
}

fn launch_detached_executable(target_exe: &Path, language_arg: Option<&str>) -> Result<(), String> {
    launch_detached_executable_with_args(target_exe, None, language_arg)
}

// Deny writes while the verified image is being renamed. Open the final
// path component itself so a reparse point cannot redirect verification.
fn verify_staged_file(path: &Path, expected: &str) -> Result<File, UpdateDownloadError> {
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_DELETE: u32 = 4;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let failure = |error| io_failure("Could not verify", path, &error);
    let mut file = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(failure)?;
    let metadata = file.metadata().map_err(failure)?;
    if !is_regular_update_file(&metadata) {
        return Err(UpdateDownloadError::NotWindowsExecutable);
    }
    if metadata.len() > MAX_DOWNLOAD_BYTES {
        return Err(UpdateDownloadError::TooLarge);
    }
    let mut prefix = [0; 2];
    file.read_exact(&mut prefix).map_err(failure)?;
    let mut hasher = Sha256Hasher::new();
    hasher.update(&prefix);
    let mut buffer = vec![0; READ_BUFFER_BYTES];
    loop {
        let count = file.read(&mut buffer).map_err(failure)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    verify_download_integrity(
        metadata.len(),
        &prefix,
        None,
        expected,
        &hasher.finalize_hex(),
    )?;
    Ok(file)
}

pub(crate) fn apply_staged_update_and_relaunch(
    mut staged: StagedExecutable,
    language_arg: Option<&str>,
    cancel: &CancelSignal,
) -> Result<ApplyOutcome, String> {
    let _verified =
        verify_staged_file(&staged.file.path, &staged.sha256).map_err(|error| error.to_string())?;
    let install_exe = resolve_install_target_exe(&staged.target_exe, &staged.filename);
    match apply_staged_update_with_launcher(
        &staged.file.path,
        &staged.target_exe,
        &install_exe,
        language_arg,
        launch_detached_executable,
    )? {
        Replacement::Relaunched => {
            staged.file.disarm();
            Ok(ApplyOutcome::Relaunched)
        }
        Replacement::ReadOnly => {
            let downloads = crate::native::downloads_dir();
            fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
            save_download(
                staged.file,
                &downloads,
                &staged.version,
                &staged.sha256,
                cancel,
            )
            .map(ApplyOutcome::SavedReadOnly)
            .map_err(|error| error.to_string())
        }
    }
}

#[derive(Debug)]
enum Replacement {
    Relaunched,
    ReadOnly,
}

enum DisplaceOutcome {
    NotNeeded,
    Displaced(PathBuf),
    ReadOnly,
}

fn restore_displaced_executable(
    install_exe: &Path,
    displaced: Option<&Path>,
) -> Result<(), String> {
    let Some(displaced) = displaced else {
        return Ok(());
    };
    fs::rename(displaced, install_exe).map_err(|error| {
        format!(
            "could not restore {} from {}: {error}",
            install_exe.display(),
            displaced.display()
        )
    })
}

fn displace_existing_install_target(
    current_exe: &Path,
    install_exe: &Path,
) -> Result<DisplaceOutcome, String> {
    if same_windows_filename(current_exe, install_exe) {
        return Ok(DisplaceOutcome::NotNeeded);
    }
    let metadata = match fs::symlink_metadata(install_exe) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(DisplaceOutcome::NotNeeded);
        }
        Err(error) => {
            return Err(format!(
                "Could not inspect existing update target {}: {error}",
                install_exe.display()
            ));
        }
    };
    if !is_regular_update_file(&metadata) {
        return Err(format!(
            "Cannot replace existing update target {} because it is not a regular file",
            install_exe.display()
        ));
    }
    let displaced = executable_displaced_path(install_exe);
    remove_stale_backup(&displaced)?;
    if let Err(error) = fs::rename(install_exe, &displaced) {
        if is_read_only_directory_error(&error) {
            return Ok(DisplaceOutcome::ReadOnly);
        }
        return Err(format!(
            "Could not move {} to {}: {error}",
            install_exe.display(),
            displaced.display()
        ));
    }
    Ok(DisplaceOutcome::Displaced(displaced))
}

fn restore_after_staged_rename_failure(
    backup: &Path,
    current_exe: &Path,
    install_exe: &Path,
    displaced: Option<&Path>,
) -> Result<(), String> {
    let mut failures = Vec::new();
    if let Err(error) = fs::rename(backup, current_exe) {
        failures.push(format!(
            "could not restore {} from {}: {error}",
            current_exe.display(),
            backup.display()
        ));
    }
    if let Some(displaced) = displaced
        && let Err(error) = fs::rename(displaced, install_exe)
    {
        failures.push(format!(
            "could not restore {} from {}: {error}",
            install_exe.display(),
            displaced.display()
        ));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!("rollback incomplete: {}", failures.join("; ")))
    }
}

fn rollback_launched_update(
    backup: &Path,
    current_exe: &Path,
    install_exe: &Path,
    staged_path: &Path,
    displaced: Option<&Path>,
) -> Result<(), String> {
    let mut failures = Vec::new();
    if let Err(move_error) = fs::rename(install_exe, staged_path)
        && let Err(remove_error) = fs::remove_file(install_exe)
    {
        failures.push(format!(
            "could not move {} back to {} ({move_error}) or remove it ({remove_error})",
            install_exe.display(),
            staged_path.display()
        ));
    }
    if let Err(restore_error) = fs::rename(backup, current_exe) {
        failures.push(format!(
            "could not restore {} from {}: {restore_error}",
            current_exe.display(),
            backup.display()
        ));
    }
    if let Some(displaced) = displaced
        && let Err(restore_error) = fs::rename(displaced, install_exe)
    {
        failures.push(format!(
            "could not restore {} from {}: {restore_error}",
            install_exe.display(),
            displaced.display()
        ));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!("rollback incomplete: {}", failures.join("; ")))
    }
}

fn apply_staged_update_with_launcher(
    staged_path: &Path,
    current_exe: &Path,
    install_exe: &Path,
    language_arg: Option<&str>,
    launch: impl FnOnce(&Path, Option<&str>) -> Result<(), String>,
) -> Result<Replacement, String> {
    let displaced = match displace_existing_install_target(current_exe, install_exe)? {
        DisplaceOutcome::ReadOnly => return Ok(Replacement::ReadOnly),
        DisplaceOutcome::NotNeeded => None,
        DisplaceOutcome::Displaced(path) => Some(path),
    };
    let backup = executable_backup_path(install_exe);
    if let Err(error) = remove_stale_backup(&backup) {
        return Err(
            match restore_displaced_executable(install_exe, displaced.as_deref()) {
                Ok(()) => error,
                Err(rollback_error) => format!("{error}; rollback incomplete: {rollback_error}"),
            },
        );
    }
    if let Err(error) = fs::rename(current_exe, &backup) {
        if let Err(rollback_error) = restore_displaced_executable(install_exe, displaced.as_deref())
        {
            return Err(format!(
                "Could not move {} to {}: {error}; rollback incomplete: {rollback_error}",
                current_exe.display(),
                backup.display()
            ));
        }
        if is_read_only_directory_error(&error) {
            return Ok(Replacement::ReadOnly);
        }
        return Err(format!(
            "Could not move {} to {}: {error}",
            current_exe.display(),
            backup.display()
        ));
    }
    if let Err(error) = fs::rename(staged_path, install_exe) {
        if let Err(rollback_error) = restore_after_staged_rename_failure(
            &backup,
            current_exe,
            install_exe,
            displaced.as_deref(),
        ) {
            return Err(format!(
                "Could not install staged update {}: {error}; {rollback_error}",
                staged_path.display()
            ));
        }
        if is_read_only_directory_error(&error) {
            return Ok(Replacement::ReadOnly);
        }
        return Err(format!(
            "Could not install staged update {}: {error}",
            staged_path.display()
        ));
    }
    let Err(error) = launch(install_exe, language_arg) else {
        if let Some(displaced) = displaced.as_deref() {
            let _ = remove_stale_backup(displaced);
        }
        return Ok(Replacement::Relaunched);
    };
    match rollback_launched_update(
        &backup,
        current_exe,
        install_exe,
        staged_path,
        displaced.as_deref(),
    ) {
        Ok(()) => Err(error),
        Err(rollback_error) => Err(format!("{error}; {rollback_error}")),
    }
}

fn rename_file_exclusively(source: &Path, destination: &Path) -> io::Result<()> {
    let source = crate::native::wide_os(source.as_os_str());
    let destination = crate::native::wide_os(destination.as_os_str());
    // SAFETY: both paths are NUL-terminated and live through the call. Zero
    // flags prohibit replacing an existing destination file.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn finalize_legacy_in_place_rename(
    profile_arg: Option<&Path>,
    language_arg: Option<&str>,
) -> bool {
    let Ok(current_exe) = std::env::current_exe() else {
        return false;
    };
    let desired_exe = resolve_install_target_exe(&current_exe, &current_release_filename());
    finalize_legacy_in_place_rename_with_launcher(
        &current_exe,
        &desired_exe,
        profile_arg,
        language_arg,
        launch_detached_executable_with_args,
    )
}

fn finalize_legacy_in_place_rename_with_launcher(
    current_exe: &Path,
    desired_exe: &Path,
    profile_arg: Option<&Path>,
    language_arg: Option<&str>,
    launch: impl FnOnce(&Path, Option<&Path>, Option<&str>) -> Result<(), String>,
) -> bool {
    let Some(old_backup) = regular_backup_path(current_exe) else {
        return false;
    };
    let current_is_versioned = current_exe
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(is_versioned_release_exe_name);
    if !current_is_versioned || same_windows_filename(current_exe, desired_exe) {
        return false;
    }
    if !matches!(
        fs::symlink_metadata(desired_exe),
        Err(error) if error.kind() == io::ErrorKind::NotFound
    ) {
        return false;
    }
    let target_backup = executable_backup_path(desired_exe);
    if remove_stale_backup(&target_backup).is_err() {
        return false;
    }
    if fs::rename(&old_backup, &target_backup).is_err() {
        return false;
    }
    if rename_file_exclusively(current_exe, desired_exe).is_err() {
        let _ = fs::rename(&target_backup, &old_backup);
        return false;
    }
    match launch(desired_exe, profile_arg, language_arg) {
        Ok(()) => true,
        Err(_) => {
            let _ = fs::rename(desired_exe, current_exe);
            let _ = fs::rename(&target_backup, &old_backup);
            false
        }
    }
}

struct StagedTempFile {
    path: PathBuf,
    file: File,
    target_exe: PathBuf,
    read_only_fallback: Option<PathBuf>,
}

#[derive(Debug)]
pub(crate) struct TempFileGuard {
    path: PathBuf,
    armed: bool,
}

impl TempFileGuard {
    pub(crate) fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            armed: true,
        }
    }

    pub(crate) fn keep(mut self) -> PathBuf {
        self.disarm();
        mem::take(&mut self.path)
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn io_failure(action: &str, path: &Path, error: &io::Error) -> UpdateDownloadError {
    UpdateDownloadError::Io(format!("{action} {}: {error}", path.display()))
}

fn create_temp_file_in(directory: &Path) -> io::Result<(PathBuf, File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    for _ in 0..1024 {
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = directory.join(format!(
            ".dvda-update-{}-{stamp:x}-{sequence}.tmp",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .share_mode(0)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique update temporary file",
    ))
}

fn is_read_only_directory_error(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied
        || error.kind() == io::ErrorKind::ReadOnlyFilesystem
        || error
            .raw_os_error()
            .is_some_and(|code| matches!(code, 5 | 19))
}

fn create_staging_file() -> Result<StagedTempFile, UpdateDownloadError> {
    let target_exe = std::env::current_exe().map_err(|error| {
        UpdateDownloadError::Io(format!("Could not locate the running executable: {error}"))
    })?;
    let parent = target_exe
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .ok_or_else(|| {
            UpdateDownloadError::Io("The running executable has no parent directory".into())
        })?;
    match create_temp_file_in(parent) {
        Ok((path, file)) => Ok(StagedTempFile {
            path,
            file,
            target_exe,
            read_only_fallback: None,
        }),
        Err(error) if is_read_only_directory_error(&error) => {
            let downloads = crate::native::downloads_dir();
            fs::create_dir_all(&downloads).map_err(|error| {
                io_failure(
                    "Could not prepare the Downloads directory",
                    &downloads,
                    &error,
                )
            })?;
            let (path, file) = create_temp_file_in(&downloads).map_err(|error| {
                io_failure("Could not create the update file in", &downloads, &error)
            })?;
            Ok(StagedTempFile {
                path,
                file,
                target_exe,
                read_only_fallback: Some(downloads),
            })
        }
        Err(error) => Err(io_failure(
            "Could not create the update staging file in",
            parent,
            &error,
        )),
    }
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn normalized_download_sha256(update: &Update) -> Result<String, UpdateDownloadError> {
    let expected_sha256 = update
        .sha256
        .as_deref()
        .ok_or(UpdateDownloadError::MissingSha256)?;
    if !is_sha256_hex(expected_sha256) {
        return Err(UpdateDownloadError::InvalidSha256);
    }
    Ok(expected_sha256.to_ascii_lowercase())
}

fn validate_download_request(
    update: &Update,
) -> Result<(Vec<String>, String), UpdateDownloadError> {
    let urls = download_urls_for(&update.download_url).ok_or(UpdateDownloadError::InvalidUrl)?;
    let _sha256 = normalized_download_sha256(update)?;
    if update.size.is_some_and(|size| size > MAX_DOWNLOAD_BYTES) {
        return Err(UpdateDownloadError::TooLarge);
    }
    let filename = urls
        .first()
        .and_then(|url| url.rsplit('/').next())
        .filter(|name| !name.is_empty())
        .ok_or(UpdateDownloadError::InvalidUrl)?
        .to_owned();
    Ok((urls, filename))
}

fn verify_download_integrity(
    downloaded: u64,
    prefix: &[u8],
    expected_size: Option<u64>,
    expected_sha256: &str,
    actual_sha256: &str,
) -> Result<(), UpdateDownloadError> {
    if downloaded < MIN_EXECUTABLE_BYTES {
        return Err(UpdateDownloadError::TooSmall);
    }
    if prefix != b"MZ".as_slice() {
        return Err(UpdateDownloadError::NotWindowsExecutable);
    }
    if let Some(expected) = expected_size
        && downloaded != expected
    {
        return Err(UpdateDownloadError::SizeMismatch {
            expected,
            actual: downloaded,
        });
    }
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err(UpdateDownloadError::HashMismatch);
    }
    Ok(())
}

fn safe_file_component(value: &str) -> String {
    let sanitized: String = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        "unknown".into()
    } else {
        sanitized.replace("..", "_")
    }
}

fn strip_ascii_prefix_ignore_case<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let bytes = value.as_bytes();
    let prefix_bytes = prefix.as_bytes();
    if bytes.len() < prefix_bytes.len()
        || !bytes[..prefix_bytes.len()].eq_ignore_ascii_case(prefix_bytes)
    {
        return None;
    }
    value.get(prefix_bytes.len()..)
}

fn strip_ascii_suffix_ignore_case<'a>(value: &'a str, suffix: &str) -> Option<&'a str> {
    let bytes = value.as_bytes();
    let suffix_bytes = suffix.as_bytes();
    if bytes.len() < suffix_bytes.len()
        || !bytes[bytes.len() - suffix_bytes.len()..].eq_ignore_ascii_case(suffix_bytes)
    {
        return None;
    }
    value.get(..bytes.len() - suffix_bytes.len())
}

fn is_ascii_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn strip_duplicate_release_suffix(value: &str) -> &str {
    if let Some(stem) = value.strip_suffix(')')
        && let Some(open) = stem.rfind(" (")
        && is_ascii_digits(&stem[open + 2..])
    {
        return &value[..open];
    }
    if let Some(dash) = value.rfind('-') {
        let suffix = &value[dash + 1..];
        if is_ascii_digits(suffix) {
            return &value[..dash];
        }
    }
    value
}

fn strip_release_arch_suffix(value: &str) -> Option<&str> {
    for architecture in ["win-x64", "win-arm64", "x64", "arm64"] {
        let Some(split) = value.len().checked_sub(architecture.len() + 1) else {
            continue;
        };
        let bytes = value.as_bytes();
        if bytes[split] == b'-'
            && bytes[split + 1..].eq_ignore_ascii_case(architecture.as_bytes())
            && value.is_char_boundary(split)
        {
            return value.get(..split);
        }
    }
    None
}

fn is_valid_release_version(version: &str) -> bool {
    let version = version.strip_prefix(['v', 'V']).unwrap_or(version);
    if version.is_empty() {
        return false;
    }
    let mut segments = 0_usize;
    for segment in version.split('.') {
        if !is_ascii_digits(segment) {
            return false;
        }
        segments += 1;
        if segments > 3 {
            return false;
        }
    }
    matches!(segments, 2 | 3)
}

fn is_versioned_release_exe_name(file_name: &str) -> bool {
    let Some(stem) = strip_ascii_suffix_ignore_case(file_name, ".exe") else {
        return false;
    };
    let Some(rest) = strip_ascii_prefix_ignore_case(stem, "DVD-Audio-Maker-") else {
        return false;
    };
    let rest = strip_duplicate_release_suffix(rest);
    let Some(version) = strip_release_arch_suffix(rest) else {
        return false;
    };
    is_valid_release_version(version)
}

fn is_safe_release_executable_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.len() < 4 || !bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".exe") {
        return false;
    }
    if name.contains(['/', '\\', ':']) || name.contains("..") {
        return false;
    }
    Path::new(name).file_name() == Some(OsStr::new(name))
}

fn resolve_install_target_exe(current_exe: &Path, release_filename: &str) -> PathBuf {
    let is_versioned = current_exe
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(is_versioned_release_exe_name);
    if is_versioned
        && is_safe_release_executable_name(release_filename)
        && let Some(parent) = current_exe.parent()
        && !parent.as_os_str().is_empty()
    {
        return parent.join(release_filename);
    }
    current_exe.to_path_buf()
}

fn saved_download_base_name(version: &str) -> String {
    let architecture = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    format!(
        "DVD-Audio-Maker-{}-win-{architecture}",
        safe_file_component(version)
    )
}

fn current_release_filename() -> String {
    format!("{}.exe", saved_download_base_name(&display_version()))
}

fn save_download(
    mut staged: TempFileGuard,
    downloads: &Path,
    version: &str,
    sha256: &str,
    cancel: &CancelSignal,
) -> Result<TempFileGuard, UpdateDownloadError> {
    // A different volume needs a private copy on the destination volume.
    // Publish only after checking that copy, using the same exclusive move.
    let mut verified_copy = None;
    let base = saved_download_base_name(version);
    for suffix in 0..=9999_u32 {
        let destination = if suffix == 0 {
            downloads.join(format!("{base}.exe"))
        } else {
            downloads.join(format!("{base}-{suffix}.exe"))
        };
        let to = crate::native::wide_os(destination.as_os_str());
        loop {
            let from = crate::native::wide_os(staged.path.as_os_str());
            if cancel.is_cancelled() {
                return Err(UpdateDownloadError::Cancelled);
            }
            // SAFETY: both paths are NUL-terminated and live through the call.
            // Zero flags prohibit replacement even if another writer races us.
            if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } != 0 {
                staged.path = destination;
                return Ok(staged);
            }
            let error = io::Error::last_os_error();
            match error.raw_os_error() {
                Some(80 | 183) => break,
                Some(17) if verified_copy.is_none() => {
                    let failure = |error| io_failure("Could not copy update to", downloads, &error);
                    let (path, file) = create_temp_file_in(downloads).map_err(failure)?;
                    let copy = TempFileGuard::new(&path);
                    let mut output = file;
                    io::copy(&mut File::open(&staged.path).map_err(failure)?, &mut output)
                        .map_err(failure)?;
                    output.sync_all().map_err(failure)?;
                    drop(output);
                    verified_copy = Some(verify_staged_file(&path, sha256)?);
                    staged = copy;
                }
                _ => {
                    return Err(io_failure(
                        "Could not save update file to",
                        &destination,
                        &error,
                    ));
                }
            }
        }
    }
    Err(UpdateDownloadError::Io(format!(
        "No free filename remains for {base}"
    )))
}

/// Check the update server for a newer stable Windows release. Each endpoint
/// receives a bounded attempt budget while the whole check shares one
/// twenty-seven-second deadline. Asynchronous `WinHTTP` completions and
/// cancellation are awaited together, so cancellation promptly wakes an
/// in-flight request without periodic polling.
pub(crate) fn check(cancel: &CancelSignal) -> Result<Option<(Update, String)>, UpdateCheckError> {
    check_with_timeout(cancel, CHECK_TIMEOUT)
}

fn attempt_deadline(now: Instant, overall_deadline: Instant, budget: Duration) -> Instant {
    (now + budget).min(overall_deadline)
}

fn is_terminal_check_error(error: &UpdateCheckError) -> bool {
    matches!(
        error,
        UpdateCheckError::Cancelled | UpdateCheckError::Update(UpdateError::InvalidCurrentVersion)
    )
}

fn stops_download_fallback(error: &UpdateDownloadError) -> bool {
    matches!(
        error,
        UpdateDownloadError::Cancelled | UpdateDownloadError::Io(_)
    )
}

fn is_github_redirect_status(status: u32) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn check_with_timeout(
    cancel: &CancelSignal,
    timeout: Duration,
) -> Result<Option<(Update, String)>, UpdateCheckError> {
    let overall_deadline = Instant::now() + timeout;
    ensure_active(cancel, overall_deadline)?;
    let mut last_error = UpdateCheckError::Transport;
    for (url, budget) in RELEASE_API_URLS.iter().copied().zip(CHECK_ATTEMPT_BUDGETS) {
        ensure_active(cancel, overall_deadline)?;
        let endpoint_deadline = attempt_deadline(Instant::now(), overall_deadline, budget);
        match check_endpoint(cancel, url, endpoint_deadline) {
            Ok(result) => return Ok(result),
            Err(error) if is_terminal_check_error(&error) => return Err(error),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

#[allow(
    clippy::too_many_lines,
    reason = "The asynchronous request lifecycle stays together so every handle and context release is visible"
)]
fn check_endpoint(
    cancel: &CancelSignal,
    url: &str,
    deadline: Instant,
) -> Result<Option<(Update, String)>, UpdateCheckError> {
    ensure_active(cancel, deadline)?;
    let (host, port, path) = parse_https_url(url).map_err(|_| UpdateCheckError::Transport)?;
    let agent = wide("DVD-Audio-Maker");
    let session = WinHttpHandle(unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_ASYNC,
        )
    });
    if session.0.is_null() {
        return Err(network_error(NetworkStage::Open, cancel, deadline));
    }
    if unsafe {
        WinHttpSetStatusCallback(
            session.0,
            Some(http_status_callback),
            WINHTTP_CALLBACK_FLAG_COMPLETIONS,
            0,
        )
    } == usize::MAX
    {
        return Err(network_error(NetworkStage::Open, cancel, deadline));
    }
    set_timeouts(session.0, cancel, deadline)?;
    let host = wide(&host);
    ensure_active(cancel, deadline)?;
    let connect = WinHttpHandle(unsafe { WinHttpConnect(session.0, host.as_ptr(), port, 0) });
    if connect.0.is_null() {
        return Err(network_error(NetworkStage::Connect, cancel, deadline));
    }
    ensure_active(cancel, deadline)?;
    let verb = wide("GET");
    let path = wide(&path);
    // The request context keeps its own strong reference until WinHTTP
    // delivers HANDLE_CLOSING, even if closing the handle returns first.
    let completion = Arc::new(Completion::new(cancel, deadline)?);
    let request = WinHttpHandle(unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if request.0.is_null() {
        return Err(network_error(NetworkStage::OpenRequest, cancel, deadline));
    }
    let callback_context = Arc::into_raw(Arc::clone(&completion));
    let context = callback_context as usize;
    // WinHttpCloseHandle can return before its final status callback. The
    // callback owns this strong reference until HANDLE_CLOSING arrives.
    let context_size = u32::try_from(mem::size_of::<usize>()).unwrap_or(0);
    if unsafe {
        WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_CONTEXT_VALUE,
            (&raw const context).cast(),
            context_size,
        )
    } == 0
    {
        // SAFETY: the context option failed before WinHTTP took ownership of
        // the strong reference created by `Arc::into_raw`, so release it here.
        unsafe {
            drop(Arc::from_raw(callback_context));
        }
        return Err(network_error(
            NetworkStage::ConfigureRequest,
            cancel,
            deadline,
        ));
    }
    let disabled = WINHTTP_DISABLE_REDIRECTS;
    if unsafe {
        WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&raw const disabled).cast(),
            4,
        )
    } == 0
    {
        return Err(network_error(
            NetworkStage::ConfigureRequest,
            cancel,
            deadline,
        ));
    }
    // Async Completion::wait_value enforces this endpoint's attempt deadline,
    // so each WinHTTP phase may use the remaining wall-clock budget without
    // premature connect timeouts on high-latency links.
    set_timeouts(request.0, cancel, deadline)?;
    let headers = wide("Accept: application/vnd.github+json, application/json\r\n");
    ensure_active(cancel, deadline)?;
    completion.arm();
    if unsafe {
        WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            ptr::null_mut(),
            0,
            0,
            context,
        )
    } == 0
    {
        return Err(network_error(NetworkStage::SendRequest, cancel, deadline));
    }
    completion.wait(
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE,
        cancel,
        deadline,
        NetworkStage::SendRequest,
    )?;
    set_timeouts(request.0, cancel, deadline)?;
    completion.arm();
    if unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) } == 0 {
        return Err(network_error(
            NetworkStage::ReceiveResponse,
            cancel,
            deadline,
        ));
    }
    completion.wait(
        WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE,
        cancel,
        deadline,
        NetworkStage::ReceiveResponse,
    )?;
    require_http_ok(&request, cancel, deadline)?;
    let response = read_release_json(&request, &completion, cancel, deadline)?;
    ensure_active(cancel, deadline)?;
    let platform = if cfg!(target_arch = "aarch64") {
        Platform::WindowsArm64
    } else {
        Platform::WindowsX64
    };
    let update =
        select_update(update_version(), &response, platform).map_err(UpdateCheckError::Update)?;
    ensure_active(cancel, deadline)?;
    Ok(update.map(|update| {
        let notes = release_notes(&response);
        (update, notes)
    }))
}

fn download_network_error(
    stage: NetworkStage,
    cancel: &CancelSignal,
    deadline: Instant,
) -> UpdateDownloadError {
    network_error(stage, cancel, deadline).into()
}

fn download_timeout_ms(
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<i32, UpdateDownloadError> {
    ensure_active(cancel, deadline)?;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(UpdateDownloadError::Timeout);
    }
    let millis = remaining
        .as_millis()
        .max(1)
        .min(DOWNLOAD_OPERATION_TIMEOUT.as_millis());
    Ok(i32::try_from(millis).unwrap_or(i32::MAX))
}

fn set_download_timeouts(
    handle: HInternet,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<(), UpdateDownloadError> {
    let timeout = download_timeout_ms(cancel, deadline)?;
    if unsafe { WinHttpSetTimeouts(handle, timeout, timeout, timeout, timeout) } == 0 {
        return Err(download_network_error(
            NetworkStage::ConfigureTimeouts,
            cancel,
            deadline,
        ));
    }
    Ok(())
}

fn query_download_status(
    request: &WinHttpHandle,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<u32, UpdateDownloadError> {
    ensure_active(cancel, deadline)?;
    let mut status = 0_u32;
    let mut status_len = u32::try_from(size_of::<u32>()).unwrap_or(4);
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&raw mut status).cast::<c_void>(),
            &raw mut status_len,
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(download_network_error(
            NetworkStage::QueryHeaders,
            cancel,
            deadline,
        ));
    }
    ensure_active(cancel, deadline)?;
    Ok(status)
}

fn query_header_utf16(request: &WinHttpHandle, info_level: u32) -> Option<String> {
    let mut length = 0_u32;
    let first = unsafe {
        WinHttpQueryHeaders(
            request.0,
            info_level,
            ptr::null(),
            ptr::null_mut(),
            &raw mut length,
            ptr::null_mut(),
        )
    };
    if first != 0 || length == 0 || length > MAX_HEADER_BYTES {
        return None;
    }
    let characters = usize::try_from(length).ok()?.checked_add(2)?;
    let mut buffer = vec![0_u16; characters];
    let mut buffer_len = u32::try_from(buffer.len().checked_mul(2)?).ok()?;
    let second = unsafe {
        WinHttpQueryHeaders(
            request.0,
            info_level,
            ptr::null(),
            buffer.as_mut_ptr().cast::<c_void>(),
            &raw mut buffer_len,
            ptr::null_mut(),
        )
    };
    if second == 0 {
        return None;
    }
    let end = buffer
        .iter()
        .position(|&value| value == 0)
        .unwrap_or(buffer.len());
    String::from_utf16(&buffer[..end]).ok()
}

fn query_location_header(
    request: &WinHttpHandle,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<Option<String>, UpdateDownloadError> {
    ensure_active(cancel, deadline)?;
    let location = query_header_utf16(request, WINHTTP_QUERY_LOCATION);
    ensure_active(cancel, deadline)?;
    Ok(location)
}

fn query_content_length_header(
    request: &WinHttpHandle,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<Option<u64>, UpdateDownloadError> {
    ensure_active(cancel, deadline)?;
    let content_length = query_header_utf16(request, WINHTTP_QUERY_CONTENT_LENGTH)
        .and_then(|value| value.trim().parse::<u64>().ok());
    ensure_active(cancel, deadline)?;
    Ok(content_length)
}

fn is_github_redirect_host(host: &str) -> bool {
    matches!(
        host,
        "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
    )
}

fn validate_github_redirect_url(location: &str) -> Option<(String, u16, String)> {
    if location.chars().any(|character| {
        character.is_whitespace() || character.is_control() || matches!(character, '\\' | '#')
    }) {
        return None;
    }
    let scheme = location.get(..8)?;
    if !scheme.eq_ignore_ascii_case("https://") {
        return None;
    }
    let rest = location.get(8..)?;
    let (authority, target_rest) = rest.split_once('/')?;
    if authority.is_empty() || authority.contains(['@', '[', ']', '?', '\\']) {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if port != "443" || host.is_empty() {
                return None;
            }
            (host, 443_u16)
        }
        None => (authority, 443_u16),
    };
    if !is_github_redirect_host(host) {
        return None;
    }
    let path_only = target_rest.split('?').next()?;
    if path_only.is_empty() {
        return None;
    }
    Some((host.to_owned(), port, format!("/{target_rest}")))
}

struct DownloadResponse {
    request: WinHttpHandle,
    _connect: WinHttpHandle,
    completion: Arc<Completion>,
}

fn configure_download_request(
    request: HInternet,
    completion: &Arc<Completion>,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<usize, UpdateDownloadError> {
    let callback_context = Arc::into_raw(Arc::clone(completion));
    let context = callback_context as usize;
    let context_size = u32::try_from(mem::size_of::<usize>()).unwrap_or(0);
    if unsafe {
        WinHttpSetOption(
            request,
            WINHTTP_OPTION_CONTEXT_VALUE,
            (&raw const context).cast(),
            context_size,
        )
    } == 0
    {
        // SAFETY: the context option failed before WinHTTP took ownership.
        unsafe {
            drop(Arc::from_raw(callback_context));
        }
        return Err(download_network_error(
            NetworkStage::ConfigureRequest,
            cancel,
            deadline,
        ));
    }
    let disabled = WINHTTP_DISABLE_REDIRECTS;
    if unsafe {
        WinHttpSetOption(
            request,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&raw const disabled).cast(),
            4,
        )
    } == 0
    {
        return Err(download_network_error(
            NetworkStage::ConfigureRequest,
            cancel,
            deadline,
        ));
    }
    set_download_timeouts(request, cancel, deadline)?;
    Ok(context)
}

fn send_download_request(
    session: HInternet,
    host: &str,
    port: u16,
    path: &str,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<DownloadResponse, UpdateDownloadError> {
    ensure_active(cancel, deadline)?;
    set_download_timeouts(session, cancel, deadline)?;
    let host_wide = wide(host);
    let connect = WinHttpHandle(unsafe { WinHttpConnect(session, host_wide.as_ptr(), port, 0) });
    if connect.0.is_null() {
        return Err(download_network_error(
            NetworkStage::Connect,
            cancel,
            deadline,
        ));
    }
    ensure_active(cancel, deadline)?;
    let verb = wide("GET");
    let path_wide = wide(path);
    let completion = Arc::new(Completion::new(cancel, deadline)?);
    let request = WinHttpHandle(unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path_wide.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if request.0.is_null() {
        return Err(download_network_error(
            NetworkStage::OpenRequest,
            cancel,
            deadline,
        ));
    }
    let context = configure_download_request(request.0, &completion, cancel, deadline)?;
    let headers = wide("Accept: application/octet-stream\r\n");
    ensure_active(cancel, deadline)?;
    completion.arm();
    if unsafe {
        WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            ptr::null_mut(),
            0,
            0,
            context,
        )
    } == 0
    {
        return Err(download_network_error(
            NetworkStage::SendRequest,
            cancel,
            deadline,
        ));
    }
    completion.wait(
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE,
        cancel,
        deadline,
        NetworkStage::SendRequest,
    )?;
    set_download_timeouts(request.0, cancel, deadline)?;
    completion.arm();
    if unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) } == 0 {
        return Err(download_network_error(
            NetworkStage::ReceiveResponse,
            cancel,
            deadline,
        ));
    }
    completion.wait(
        WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE,
        cancel,
        deadline,
        NetworkStage::ReceiveResponse,
    )?;
    Ok(DownloadResponse {
        request,
        _connect: connect,
        completion,
    })
}

fn open_download_response(
    session: HInternet,
    host: &str,
    port: u16,
    path: &str,
    cancel: &CancelSignal,
    initial_deadline: Instant,
) -> Result<DownloadResponse, UpdateDownloadError> {
    let allow_redirects = host == "github.com";
    let mut current_host = host.to_owned();
    let mut current_port = port;
    let mut current_path = path.to_owned();
    let mut redirects = 0_u8;
    loop {
        let response = send_download_request(
            session,
            &current_host,
            current_port,
            &current_path,
            cancel,
            initial_deadline,
        )?;
        let status = query_download_status(&response.request, cancel, initial_deadline)?;
        if status == 200 {
            return Ok(response);
        }
        if !allow_redirects || !is_github_redirect_status(status) {
            return Err(UpdateDownloadError::Http(status));
        }
        if redirects >= MAX_GITHUB_REDIRECTS {
            return Err(UpdateDownloadError::InvalidUrl);
        }
        let Some(location) = query_location_header(&response.request, cancel, initial_deadline)?
        else {
            return Err(UpdateDownloadError::InvalidUrl);
        };
        let Some((next_host, next_port, next_path)) = validate_github_redirect_url(&location)
        else {
            return Err(UpdateDownloadError::InvalidUrl);
        };
        drop(response);
        ensure_active(cancel, initial_deadline)?;
        current_host = next_host;
        current_port = next_port;
        current_path = next_path;
        redirects += 1;
    }
}

fn reset_staged_output(
    output: &mut File,
    staged_path: &Path,
    total: Option<u64>,
    on_event: &mut impl FnMut(DownloadEvent),
) -> Result<(), UpdateDownloadError> {
    output
        .set_len(0)
        .map_err(|error| io_failure("Could not truncate update file", staged_path, &error))?;
    output
        .seek(SeekFrom::Start(0))
        .map_err(|error| io_failure("Could not rewind update file", staged_path, &error))?;
    on_event(DownloadEvent::Progress {
        downloaded: 0,
        total,
    });
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "The async WinHTTP read loop stays together with its progress and integrity checks"
)]
fn download_candidate(
    session: HInternet,
    url: &str,
    update: &Update,
    expected_sha256: &str,
    output: &mut File,
    staged_path: &Path,
    cancel: &CancelSignal,
    overall_deadline: Instant,
    initial_deadline: Instant,
    on_event: &mut impl FnMut(DownloadEvent),
) -> Result<(), UpdateDownloadError> {
    let (host, port, path) = parse_https_url(url).map_err(|_| UpdateDownloadError::InvalidUrl)?;
    let response = open_download_response(session, &host, port, &path, cancel, initial_deadline)?;
    let content_length = query_content_length_header(&response.request, cancel, initial_deadline)?;
    if let Some(header_len) = content_length {
        if header_len > MAX_DOWNLOAD_BYTES {
            return Err(UpdateDownloadError::TooLarge);
        }
        if let Some(expected) = update.size
            && header_len != expected
        {
            return Err(UpdateDownloadError::SizeMismatch {
                expected,
                actual: header_len,
            });
        }
    }
    let expected_size = update.size.or(content_length);
    let mut downloaded = 0_u64;
    let mut prefix = Vec::with_capacity(2);
    let mut hasher = Sha256Hasher::new();
    let mut last_progress = Instant::now();
    on_event(DownloadEvent::Progress {
        downloaded,
        total: expected_size,
    });
    loop {
        set_download_timeouts(response.request.0, cancel, overall_deadline)?;
        response.completion.arm();
        if unsafe { WinHttpQueryDataAvailable(response.request.0, ptr::null_mut()) } == 0 {
            return Err(download_network_error(
                NetworkStage::ReadResponse,
                cancel,
                overall_deadline,
            ));
        }
        let available = response.completion.wait_value(
            WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE,
            cancel,
            overall_deadline,
            NetworkStage::ReadResponse,
        )?;
        if available == 0 {
            break;
        }
        if downloaded.saturating_add(u64::from(available)) > MAX_DOWNLOAD_BYTES {
            return Err(UpdateDownloadError::TooLarge);
        }
        let to_read = usize::try_from(available)
            .unwrap_or(READ_BUFFER_BYTES)
            .min(READ_BUFFER_BYTES);
        response.completion.arm();
        if unsafe {
            WinHttpReadData(
                response.request.0,
                response.completion.buffer_pointer(),
                u32::try_from(to_read).unwrap_or(0),
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(download_network_error(
                NetworkStage::ReadResponse,
                cancel,
                overall_deadline,
            ));
        }
        let read = usize::try_from(response.completion.wait_value(
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            cancel,
            overall_deadline,
            NetworkStage::ReadResponse,
        )?)
        .unwrap_or(0)
        .min(to_read);
        if read == 0 {
            return Err(UpdateDownloadError::Transport);
        }
        let bytes = response.completion.read_bytes(read);
        if prefix.len() < 2 {
            let needed = 2 - prefix.len();
            prefix.extend_from_slice(&bytes[..bytes.len().min(needed)]);
        }
        hasher.update(bytes);
        output
            .write_all(bytes)
            .map_err(|error| io_failure("Could not write update file", staged_path, &error))?;
        downloaded = downloaded
            .checked_add(u64::try_from(read).unwrap_or(u64::MAX))
            .ok_or(UpdateDownloadError::TooLarge)?;
        if last_progress.elapsed() >= DOWNLOAD_PROGRESS_INTERVAL {
            on_event(DownloadEvent::Progress {
                downloaded,
                total: expected_size,
            });
            last_progress = Instant::now();
        }
    }
    ensure_active(cancel, overall_deadline)?;
    on_event(DownloadEvent::Progress {
        downloaded,
        total: expected_size,
    });
    on_event(DownloadEvent::Verifying);
    output
        .flush()
        .map_err(|error| io_failure("Could not flush update file", staged_path, &error))?;
    output
        .sync_all()
        .map_err(|error| io_failure("Could not finalize update file", staged_path, &error))?;
    let actual_sha256 = hasher.finalize_hex();
    verify_download_integrity(
        downloaded,
        &prefix,
        expected_size,
        expected_sha256,
        &actual_sha256,
    )?;
    Ok(())
}

/// Stream a verified Windows executable update into a staging file. The caller
/// receives throttled progress events, then applies the staging file or reveals
/// the verified downloads copy when the installation directory is read-only.
/// Candidate endpoints are tried in strict priority order and share one
/// overall fifteen-minute deadline.
#[allow(
    clippy::too_many_lines,
    reason = "The async WinHTTP request lifecycle and staging cleanup remain together for auditability"
)]
pub(crate) fn download_update(
    update: &Update,
    cancel: &CancelSignal,
    mut on_event: impl FnMut(DownloadEvent),
) -> Result<DownloadOutcome, UpdateDownloadError> {
    let (urls, filename) = validate_download_request(update)?;
    let expected_sha256 = normalized_download_sha256(update)?;
    let deadline = Instant::now() + DOWNLOAD_TIMEOUT;
    ensure_active(cancel, deadline)?;
    let staged = create_staging_file()?;
    let guard = TempFileGuard::new(&staged.path);
    let StagedTempFile {
        path: staged_path,
        file: mut output,
        target_exe,
        read_only_fallback,
    } = staged;

    let agent = wide("DVD-Audio-Maker");
    let session = WinHttpHandle(unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_ASYNC,
        )
    });
    if session.0.is_null() {
        return Err(download_network_error(NetworkStage::Open, cancel, deadline));
    }
    if unsafe {
        WinHttpSetStatusCallback(
            session.0,
            Some(http_status_callback),
            WINHTTP_CALLBACK_FLAG_COMPLETIONS,
            0,
        )
    } == usize::MAX
    {
        return Err(download_network_error(NetworkStage::Open, cancel, deadline));
    }

    let total = update.size;
    let mut last_error = None;
    let mut completed = false;
    for (index, candidate_url) in urls.iter().enumerate() {
        ensure_active(cancel, deadline)?;
        if index > 0 {
            reset_staged_output(&mut output, &staged_path, total, &mut on_event)?;
        }
        let tier_timeout = DOWNLOAD_TIER_TIMEOUTS
            .get(index)
            .copied()
            .unwrap_or(DOWNLOAD_OPERATION_TIMEOUT);
        let initial_deadline = attempt_deadline(Instant::now(), deadline, tier_timeout);
        let result = download_candidate(
            session.0,
            candidate_url,
            update,
            &expected_sha256,
            &mut output,
            &staged_path,
            cancel,
            deadline,
            initial_deadline,
            &mut on_event,
        );
        match result {
            Ok(()) => {
                completed = true;
                break;
            }
            Err(error) if stops_download_fallback(&error) => return Err(error),
            Err(error) => last_error = Some(error),
        }
    }
    if !completed {
        return Err(last_error.unwrap_or(UpdateDownloadError::Transport));
    }
    drop(output);
    if let Some(downloads_dir) = read_only_fallback {
        let _verified = verify_staged_file(&staged_path, &expected_sha256)?;
        return save_download(
            guard,
            &downloads_dir,
            &update.version,
            &expected_sha256,
            cancel,
        )
        .map(DownloadOutcome::SavedReadOnly);
    }
    Ok(DownloadOutcome::ReadyToRestart(StagedExecutable {
        file: guard,
        target_exe,
        filename,
        version: update.version.clone(),
        sha256: expected_sha256,
    }))
}

fn set_timeouts(
    handle: HInternet,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<(), UpdateCheckError> {
    let timeout = remaining_timeout_ms(cancel, deadline)?;
    if unsafe { WinHttpSetTimeouts(handle, timeout, timeout, timeout, timeout) } == 0 {
        return Err(network_error(
            NetworkStage::ConfigureTimeouts,
            cancel,
            deadline,
        ));
    }
    Ok(())
}

fn remaining_timeout_ms(cancel: &CancelSignal, deadline: Instant) -> Result<i32, UpdateCheckError> {
    ensure_active(cancel, deadline)?;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(UpdateCheckError::Timeout);
    }
    // Round up so a sub-millisecond remainder never turns into a zero timeout.
    let millis = remaining.as_millis().max(1);
    Ok(i32::try_from(millis)
        .unwrap_or(i32::MAX)
        .min(i32::try_from(CHECK_TIMEOUT.as_millis()).unwrap_or(i32::MAX)))
}

fn ensure_active(cancel: &CancelSignal, deadline: Instant) -> Result<(), UpdateCheckError> {
    if cancel.is_cancelled() {
        return Err(UpdateCheckError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(UpdateCheckError::Timeout);
    }
    Ok(())
}

fn network_error(
    stage: NetworkStage,
    cancel: &CancelSignal,
    deadline: Instant,
) -> UpdateCheckError {
    let code = std::io::Error::last_os_error()
        .raw_os_error()
        .map_or(0, |raw| u32::from_ne_bytes(raw.to_ne_bytes()));
    network_error_code(stage, cancel, deadline, code)
}

fn network_error_code(
    stage: NetworkStage,
    cancel: &CancelSignal,
    deadline: Instant,
    code: u32,
) -> UpdateCheckError {
    if cancel.is_cancelled() {
        return UpdateCheckError::Cancelled;
    }
    if Instant::now() >= deadline || code == ERROR_WINHTTP_TIMEOUT {
        return UpdateCheckError::Timeout;
    }
    if code == 0 {
        return UpdateCheckError::Transport;
    }
    UpdateCheckError::Network {
        stage,
        code: Some(code),
        detail: network_error_detail(code),
    }
}

fn network_error_detail(code: u32) -> String {
    if (12_000..=12_199).contains(&code)
        && let Some(detail) = winhttp_error_message(code)
    {
        return format!("{code}: {detail}");
    }
    let raw = i32::from_ne_bytes(code.to_ne_bytes());
    std::io::Error::from_raw_os_error(raw).to_string()
}

fn winhttp_error_message(code: u32) -> Option<String> {
    let module_name = wide("winhttp.dll");
    let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let mut buffer = [0_u16; 1024];
    let length = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_IGNORE_INSERTS,
            module,
            code,
            0,
            buffer.as_mut_ptr(),
            u32::try_from(buffer.len()).unwrap_or(1024),
            ptr::null(),
        )
    };
    let length = usize::try_from(length).ok()?;
    let text = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]);
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn require_http_ok(
    request: &WinHttpHandle,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<(), UpdateCheckError> {
    ensure_active(cancel, deadline)?;
    let mut status = 0u32;
    let mut status_len = u32::try_from(size_of::<u32>()).unwrap_or(4);
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&raw mut status).cast::<c_void>(),
            &raw mut status_len,
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(network_error(NetworkStage::QueryHeaders, cancel, deadline));
    }
    ensure_active(cancel, deadline)?;
    if status == 200 {
        Ok(())
    } else {
        Err(UpdateCheckError::Http(status))
    }
}

fn read_release_json(
    request: &WinHttpHandle,
    completion: &Completion,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<String, UpdateCheckError> {
    let mut body = Vec::new();
    loop {
        set_timeouts(request.0, cancel, deadline)?;
        completion.arm();
        if unsafe { WinHttpQueryDataAvailable(request.0, ptr::null_mut()) } == 0 {
            return Err(network_error(NetworkStage::ReadResponse, cancel, deadline));
        }
        let available = completion.wait_value(
            WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE,
            cancel,
            deadline,
            NetworkStage::ReadResponse,
        )?;
        if available == 0 {
            break;
        }
        if body
            .len()
            .saturating_add(usize::try_from(available).unwrap_or(usize::MAX))
            > MAX_RESPONSE_BYTES
        {
            return Err(UpdateCheckError::ResponseTooLarge);
        }
        let to_read = usize::try_from(available)
            .unwrap_or(READ_BUFFER_BYTES)
            .min(READ_BUFFER_BYTES);
        completion.arm();
        if unsafe {
            WinHttpReadData(
                request.0,
                completion.buffer_pointer(),
                u32::try_from(to_read).unwrap_or(0),
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(network_error(NetworkStage::ReadResponse, cancel, deadline));
        }
        let read = usize::try_from(completion.wait_value(
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            cancel,
            deadline,
            NetworkStage::ReadResponse,
        )?)
        .unwrap_or(0)
        .min(to_read);
        if read == 0 {
            return Err(UpdateCheckError::Transport);
        }
        if body.len().saturating_add(read) > MAX_RESPONSE_BYTES {
            return Err(UpdateCheckError::ResponseTooLarge);
        }
        body.extend_from_slice(completion.read_bytes(read));
    }
    String::from_utf8(body).map_err(|_| UpdateCheckError::InvalidUtf8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NetworkStage {
    Open,
    ConfigureTimeouts,
    Connect,
    OpenRequest,
    ConfigureRequest,
    SendRequest,
    ReceiveResponse,
    QueryHeaders,
    ReadResponse,
}

#[derive(Debug)]
pub(crate) enum UpdateCheckError {
    Network {
        stage: NetworkStage,
        code: Option<u32>,
        detail: String,
    },
    Timeout,
    Cancelled,
    Transport,
    Http(u32),
    ResponseTooLarge,
    InvalidUtf8,
    Update(UpdateError),
}

impl UpdateCheckError {
    #[allow(
        clippy::too_many_lines,
        reason = "All five translations stay adjacent to their error cases for review"
    )]
    pub(crate) fn localized(&self, lang: Lang) -> String {
        match self {
            Self::Network {
                stage,
                code,
                detail,
            } => phrase(
                lang,
                "无法连接更新服务器（{stage}，错误代码 {code}）：{detail}",
                "無法連線至更新伺服器（{stage}，錯誤代碼 {code}）：{detail}",
                "Could not reach the update server ({stage}, error {code}): {detail}",
                "更新サーバーに接続できません（{stage}、エラー {code}）：{detail}",
                "업데이트 서버에 연결하지 못했습니다({stage}, 오류 {code}): {detail}",
            )
            .replace("{stage}", network_stage_text(*stage, lang))
            .replace(
                "{code}",
                &code.map_or_else(|| "-".to_owned(), |value| value.to_string()),
            )
            .replace("{detail}", detail),
            Self::Timeout => phrase(
                lang,
                "检查更新超时（27 秒），请检查网络连接后重试。",
                "檢查更新逾時（27 秒），請檢查網路連線後重試。",
                "The update check timed out after 27 seconds. Check your connection and try again.",
                "更新確認が 27 秒以内に完了しませんでした。ネットワーク接続を確認して再試行してください。",
                "업데이트 확인이 27초 안에 완료되지 않았습니다. 네트워크 연결을 확인한 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Cancelled => phrase(
                lang,
                "已取消检查更新。",
                "已取消檢查更新。",
                "The update check was cancelled.",
                "更新確認をキャンセルしました。",
                "업데이트 확인을 취소했습니다.",
            )
            .to_owned(),
            Self::Transport => phrase(
                lang,
                "无法完成更新检查，请稍后重试。",
                "無法完成更新檢查，請稍後重試。",
                "The update check could not be completed. Try again later.",
                "更新確認を完了できませんでした。しばらくしてから再試行してください。",
                "업데이트 확인을 완료하지 못했습니다. 잠시 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Http(403) => phrase(
                lang,
                "更新服务器拒绝了更新检查（HTTP 403），可能已达到 API 请求次数限制。",
                "更新伺服器拒絕了更新檢查（HTTP 403），可能已達到 API 要求次數限制。",
                "The update server denied the update check (HTTP 403). The API rate limit may have been reached.",
                "更新サーバーが更新確認を拒否しました（HTTP 403）。API の利用回数制限に達した可能性があります。",
                "업데이트 서버가 업데이트 확인을 거부했습니다(HTTP 403). API 요청 한도에 도달했을 수 있습니다.",
            )
            .to_owned(),
            Self::Http(429) => phrase(
                lang,
                "更新服务器限制了请求频率（HTTP 429），请稍后重试。",
                "更新伺服器限制了要求頻率（HTTP 429），請稍後重試。",
                "The update server rate-limited the request (HTTP 429). Try again later.",
                "更新サーバーによるリクエスト頻度の制限を受けました（HTTP 429）。しばらくしてから再試行してください。",
                "업데이트 서버가 요청 빈도를 제한했습니다(HTTP 429). 잠시 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Http(status) => phrase(
                lang,
                "更新服务器返回了 HTTP {status}。",
                "更新伺服器傳回了 HTTP {status}。",
                "The release API returned HTTP {status}.",
                "リリース API が HTTP {status} を返しました。",
                "릴리스 API가 HTTP {status} 응답을 반환했습니다.",
            )
            .replace("{status}", &status.to_string()),
            Self::ResponseTooLarge => phrase(
                lang,
                "更新信息超过 1 MiB，无法显示。",
                "更新資訊超過 1 MiB，無法顯示。",
                "The release information exceeds 1 MiB and cannot be displayed.",
                "更新情報が 1 MiB を超えているため表示できません。",
                "업데이트 정보가 1 MiB를 초과하여 표시할 수 없습니다.",
            )
            .to_owned(),
            Self::InvalidUtf8 => phrase(
                lang,
                "更新服务器返回了无法识别的文本。",
                "更新伺服器傳回了無法識別的文字。",
                "The release API returned text that is not valid UTF-8.",
                "リリース API から読み取れない文字列が返されました。",
                "릴리스 API가 올바르지 않은 UTF-8 텍스트를 반환했습니다.",
            )
            .to_owned(),
            Self::Update(error) => match error {
                UpdateError::InvalidCurrentVersion => phrase(
                    lang,
                    "当前应用版本号无效。",
                    "目前應用程式版本號無效。",
                    "The current application version is invalid.",
                    "現在のアプリのバージョンが無効です。",
                    "현재 앱 버전이 올바르지 않습니다.",
                ),
                UpdateError::InvalidResponse => phrase(
                    lang,
                    "更新服务器返回的数据无效。",
                    "更新伺服器傳回的資料無效。",
                    "The release API returned invalid data.",
                    "リリース API から無効なデータが返されました。",
                    "릴리스 API가 올바르지 않은 데이터를 반환했습니다.",
                ),
                UpdateError::InvalidReleaseVersion => phrase(
                    lang,
                    "更新服务器返回的版本号无效。",
                    "更新伺服器傳回的版本號無效。",
                    "The release API returned an invalid version.",
                    "リリース API から無効なバージョンが返されました。",
                    "릴리스 API가 올바르지 않은 버전을 반환했습니다.",
                ),
                UpdateError::InvalidAsset => phrase(
                    lang,
                    "更新下载地址无效或不唯一。",
                    "更新下載位址無效或不唯一。",
                    "The update download address is invalid or ambiguous.",
                    "更新のダウンロード先が無効、または一意に特定できません。",
                    "업데이트 다운로드 주소가 올바르지 않거나 하나로 특정되지 않습니다.",
                ),
            }
            .to_owned(),
        }
    }
}

impl fmt::Display for UpdateCheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.localized(Lang::En))
    }
}

#[derive(Debug)]
pub(crate) enum UpdateDownloadError {
    InvalidUrl,
    MissingSha256,
    InvalidSha256,
    TooLarge,
    TooSmall,
    NotWindowsExecutable,
    SizeMismatch {
        expected: u64,
        actual: u64,
    },
    HashMismatch,
    Timeout,
    Cancelled,
    Http(u32),
    Transport,
    Network {
        stage: NetworkStage,
        code: Option<u32>,
        detail: String,
    },
    Io(String),
}

impl From<UpdateCheckError> for UpdateDownloadError {
    fn from(error: UpdateCheckError) -> Self {
        match error {
            UpdateCheckError::Network {
                stage,
                code,
                detail,
            } => Self::Network {
                stage,
                code,
                detail,
            },
            UpdateCheckError::Timeout => Self::Timeout,
            UpdateCheckError::Cancelled => Self::Cancelled,
            UpdateCheckError::Http(status) => Self::Http(status),
            UpdateCheckError::ResponseTooLarge => Self::TooLarge,
            UpdateCheckError::Transport
            | UpdateCheckError::InvalidUtf8
            | UpdateCheckError::Update(_) => Self::Transport,
        }
    }
}

impl UpdateDownloadError {
    #[allow(
        clippy::too_many_lines,
        reason = "All five translations stay adjacent to their download failure cases for review"
    )]
    pub(crate) fn localized(&self, lang: Lang) -> String {
        match self {
            Self::InvalidUrl => phrase(
                lang,
                "更新下载地址无效。",
                "更新下載位址無效。",
                "The update download address is invalid.",
                "更新のダウンロード先が無効です。",
                "업데이트 다운로드 주소가 올바르지 않습니다.",
            )
            .to_owned(),
            Self::MissingSha256 => phrase(
                lang,
                "此版本未提供 SHA-256 校验值，无法安全地自动替换程序。",
                "此版本未提供 SHA-256 校驗值，無法安全地自動取代程式。",
                "This release does not provide a SHA-256 checksum, so the update cannot be installed automatically.",
                "このリリースには SHA-256 チェックサムがないため、自動的に更新できません。",
                "이 릴리스에는 SHA-256 체크섬이 없어 업데이트를 자동으로 설치할 수 없습니다.",
            )
            .to_owned(),
            Self::InvalidSha256 => phrase(
                lang,
                "版本提供的 SHA-256 校验值无效。",
                "版本提供的 SHA-256 校驗值無效。",
                "The release provides an invalid SHA-256 checksum.",
                "リリースが無効な SHA-256 チェックサムを提供しています。",
                "릴리스가 올바르지 않은 SHA-256 체크섬을 제공합니다.",
            )
            .to_owned(),
            Self::TooLarge => phrase(
                lang,
                "更新文件超过 256 MiB 的下载上限。",
                "更新檔案超過 256 MiB 的下載上限。",
                "The update exceeds the 256 MiB download limit.",
                "更新ファイルが 256 MiB のダウンロード上限を超えています。",
                "업데이트 파일이 256 MiB 다운로드 제한을 초과했습니다.",
            )
            .to_owned(),
            Self::TooSmall => phrase(
                lang,
                "下载的文件过小，不是有效的 Windows 可执行文件。",
                "下載的檔案過小，不是有效的 Windows 執行檔。",
                "The downloaded file is too small to be a valid Windows executable.",
                "ダウンロードしたファイルが小さすぎるため、有効な Windows 実行ファイルではありません。",
                "다운로드한 파일이 너무 작아 올바른 Windows 실행 파일이 아닙니다.",
            )
            .to_owned(),
            Self::NotWindowsExecutable => phrase(
                lang,
                "下载的文件不是有效的 Windows 可执行文件。",
                "下載的檔案不是有效的 Windows 執行檔。",
                "The downloaded file is not a valid Windows executable.",
                "ダウンロードしたファイルは有効な Windows 実行ファイルではありません。",
                "다운로드한 파일이 올바른 Windows 실행 파일이 아닙니다.",
            )
            .to_owned(),
            Self::SizeMismatch { expected, actual } => phrase(
                lang,
                "下载文件大小不匹配（预期 {expected} 字节，实际 {actual} 字节）。",
                "下載檔案大小不符（預期 {expected} 位元組，實際 {actual} 位元組）。",
                "The downloaded file size did not match the release metadata (expected {expected} bytes, got {actual}).",
                "ダウンロードしたファイルのサイズがリリース情報と一致しません（予期 {expected} バイト、実際 {actual} バイト）。",
                "다운로드한 파일 크기가 릴리스 정보와 일치하지 않습니다(예상 {expected}바이트, 실제 {actual}바이트).",
            )
            .replace("{expected}", &expected.to_string())
            .replace("{actual}", &actual.to_string()),
            Self::HashMismatch => phrase(
                lang,
                "下载文件的 SHA-256 校验失败。",
                "下載檔案的 SHA-256 校驗失敗。",
                "The downloaded file failed SHA-256 verification.",
                "ダウンロードしたファイルの SHA-256 検証に失敗しました。",
                "다운로드한 파일의 SHA-256 검증에 실패했습니다.",
            )
            .to_owned(),
            Self::Timeout => phrase(
                lang,
                "下载更新超时，请检查网络连接后重试。",
                "下載更新逾時，請檢查網路連線後重試。",
                "The update download timed out. Check your connection and try again.",
                "更新のダウンロードがタイムアウトしました。ネットワーク接続を確認して再試行してください。",
                "업데이트 다운로드 시간이 초과되었습니다. 네트워크 연결을 확인한 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Cancelled => phrase(
                lang,
                "已取消下载更新。",
                "已取消下載更新。",
                "The update download was cancelled.",
                "更新のダウンロードをキャンセルしました。",
                "업데이트 다운로드를 취소했습니다.",
            )
            .to_owned(),
            Self::Http(status) => phrase(
                lang,
                "更新服务器返回了 HTTP {status}。",
                "更新伺服器傳回了 HTTP {status}。",
                "The update server returned HTTP {status}.",
                "更新サーバーが HTTP {status} を返しました。",
                "업데이트 서버가 HTTP {status} 응답을 반환했습니다.",
            )
            .replace("{status}", &status.to_string()),
            Self::Transport => phrase(
                lang,
                "无法完成更新下载，请稍后重试。",
                "無法完成更新下載，請稍後重試。",
                "The update download could not be completed. Try again later.",
                "更新のダウンロードを完了できませんでした。しばらくしてから再試行してください。",
                "업데이트 다운로드를 완료하지 못했습니다. 잠시 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Network {
                stage,
                code,
                detail,
            } => phrase(
                lang,
                "下载更新时无法连接更新服务器（{stage}，错误代码 {code}）：{detail}",
                "下載更新時無法連線至更新伺服器（{stage}，錯誤代碼 {code}）：{detail}",
                "Could not reach the update server while downloading ({stage}, error {code}): {detail}",
                "更新のダウンロード中に更新サーバーへ接続できません（{stage}、エラー {code}）：{detail}",
                "업데이트 다운로드 중 업데이트 서버에 연결하지 못했습니다({stage}, 오류 {code}): {detail}",
            )
            .replace("{stage}", network_stage_text(*stage, lang))
            .replace(
                "{code}",
                &code.map_or_else(|| "-".to_owned(), |value| value.to_string()),
            )
            .replace("{detail}", detail),
            Self::Io(detail) => phrase(
                lang,
                "无法保存或校验更新文件：{detail}",
                "無法儲存或校驗更新檔案：{detail}",
                "Could not save or verify the update file: {detail}",
                "更新ファイルを保存または検証できません：{detail}",
                "업데이트 파일을 저장하거나 검증하지 못했습니다: {detail}",
            )
            .replace("{detail}", detail),
        }
    }
}

impl fmt::Display for UpdateDownloadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.localized(Lang::En))
    }
}

impl std::error::Error for UpdateDownloadError {}

fn network_stage_text(stage: NetworkStage, lang: Lang) -> &'static str {
    match stage {
        NetworkStage::Open => phrase(
            lang,
            "打开会话",
            "開啟工作階段",
            "open session",
            "セッションを開く",
            "세션 열기",
        ),
        NetworkStage::ConfigureTimeouts => phrase(
            lang,
            "设置超时",
            "設定逾時",
            "set timeout",
            "タイムアウト設定",
            "시간 제한 설정",
        ),
        NetworkStage::Connect => phrase(lang, "建立连接", "建立連線", "connect", "接続", "연결"),
        NetworkStage::OpenRequest => phrase(
            lang,
            "创建请求",
            "建立要求",
            "create request",
            "要求を作成",
            "요청 생성",
        ),
        NetworkStage::ConfigureRequest => phrase(
            lang,
            "配置请求",
            "設定要求",
            "configure request",
            "要求を設定",
            "요청 설정",
        ),
        NetworkStage::SendRequest => phrase(
            lang,
            "发送请求",
            "傳送要求",
            "send request",
            "要求を送信",
            "요청 전송",
        ),
        NetworkStage::ReceiveResponse => phrase(
            lang,
            "等待响应",
            "等候回應",
            "receive response",
            "応答を待機",
            "응답 대기",
        ),
        NetworkStage::QueryHeaders => phrase(
            lang,
            "读取响应头",
            "讀取回應標頭",
            "read response headers",
            "応答ヘッダーを読み取り",
            "응답 헤더 읽기",
        ),
        NetworkStage::ReadResponse => phrase(
            lang,
            "读取响应",
            "讀取回應",
            "read response",
            "応答を読み取り",
            "응답 읽기",
        ),
    }
}

fn phrase(
    lang: Lang,
    zh: &'static str,
    zh_hant: &'static str,
    en: &'static str,
    ja: &'static str,
    ko: &'static str,
) -> &'static str {
    match lang {
        Lang::Zh => zh,
        Lang::ZhHant => zh_hant,
        Lang::En => en,
        Lang::Ja => ja,
        Lang::Ko => ko,
    }
}

fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "E_RELEASE_URL_SCHEME".to_owned())?;
    let (authority, path) = rest
        .find('/')
        .map_or((rest, "/"), |index| (&rest[..index], &rest[index..]));
    if authority.is_empty() || authority.contains(['@', '[', '?', '#', '\\']) {
        return Err("E_RELEASE_URL_AUTHORITY".into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            let parsed = port
                .parse::<u16>()
                .map_err(|_| "E_RELEASE_URL_PORT".to_owned())?;
            if parsed == 0 {
                return Err("E_RELEASE_URL_PORT".into());
            }
            (host, parsed)
        }
        Some(_) => return Err("E_RELEASE_URL_PORT".into()),
        None => (authority, 443),
    };
    if host.is_empty() {
        return Err("E_RELEASE_URL_HOST".into());
    }
    Ok((host.to_owned(), port, path.to_owned()))
}

/// Release bodies from the update server are Markdown. Convert the common formatting to plain
/// display text before handing it to Slint, preserving angle-bracket literals
/// while stripping control and Unicode bidi-override characters.
fn release_notes(response_json: &str) -> String {
    let body = serde_json::from_str::<serde_json::Value>(response_json)
        .ok()
        .and_then(|value| {
            value
                .get("body")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    markdown_to_plain_text(&body)
}

// Render the release body in a plain selectable field. Preserve paths, URLs
// and inline code verbatim, and normalize the common Markdown heading/list syntax.
fn markdown_to_plain_text(markdown: &str) -> String {
    let mut output = Vec::new();
    for line in markdown.lines() {
        let line = line.trim_end();
        let heading = line.trim_start_matches('#');
        if heading.len() != line.len() && heading.starts_with(' ') {
            output.push(heading.trim_start().to_owned());
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            output.push(format!("• {item}"));
        } else {
            output.push(line.to_owned());
        }
    }
    clean_plain_text(&output.join("\n"))
}

fn clean_plain_text(text: &str) -> String {
    text.chars()
        .filter(|character| {
            matches!(*character, '\n' | '\t')
                || (!character.is_control()
                    && !matches!(
                        *character,
                        '\u{200e}'
                            | '\u{200f}'
                            | '\u{202a}'..='\u{202e}'
                            | '\u{2066}'..='\u{2069}'
                    ))
        })
        .collect::<String>()
        .replace('\t', "    ")
        .trim_end()
        .to_owned()
}

fn wide(value: &str) -> Vec<u16> {
    crate::native::wide(value)
}

struct Completion {
    event: OwnedHandle,
    status: AtomicU32,
    error: AtomicU32,
    value: AtomicU32,
    // WinHttpReadData may still write this buffer after cancellation returns.
    // The callback context keeps the allocation alive through HANDLE_CLOSING.
    // `AtomicU8` provides interior mutability so `Completion` is automatically
    // `Sync` without a manual implementation.
    buffer: Box<[AtomicU8]>,
}

// The private control flow performs one WinHTTP operation at a time. The
// callback publishes completion with release ordering before the waiter reads
// the buffer, and any cancelled read keeps the allocation alive until closing.
impl Completion {
    fn new(cancel: &CancelSignal, deadline: Instant) -> Result<Self, UpdateCheckError> {
        ensure_active(cancel, deadline)?;
        let event = create_event(0)
            .map_err(|_| network_error(NetworkStage::ConfigureRequest, cancel, deadline))?;
        Ok(Self {
            event,
            status: AtomicU32::new(0),
            error: AtomicU32::new(0),
            value: AtomicU32::new(0),
            buffer: (0..READ_BUFFER_BYTES).map(|_| AtomicU8::new(0)).collect(),
        })
    }

    fn buffer_pointer(&self) -> *mut c_void {
        // SAFETY: `AtomicU8` provides the interior mutability needed for
        // WinHTTP to fill the boxed storage through this shared reference, and
        // the allocation stays alive through HANDLE_CLOSING.
        self.buffer.as_ptr().cast_mut().cast()
    }

    fn read_bytes(&self, length: usize) -> &[u8] {
        debug_assert!(length <= READ_BUFFER_BYTES);
        let pointer = self.buffer.as_ptr().cast::<u8>();
        // SAFETY: wait_value acquired READ_COMPLETE before this call, and no
        // WinHTTP read is started again until the returned slice is consumed.
        // The boxed buffer owns `READ_BUFFER_BYTES` initialized bytes and stays
        // alive through HANDLE_CLOSING.
        unsafe { std::slice::from_raw_parts(pointer, length) }
    }

    fn arm(&self) {
        self.status.store(0, Ordering::Relaxed);
        self.error.store(0, Ordering::Relaxed);
        self.value.store(0, Ordering::Relaxed);
        unsafe {
            ResetEvent(self.event.as_raw_handle());
        }
    }

    fn wait(
        &self,
        expected: u32,
        cancel: &CancelSignal,
        deadline: Instant,
        stage: NetworkStage,
    ) -> Result<(), UpdateCheckError> {
        self.wait_value(expected, cancel, deadline, stage)
            .map(|_| ())
    }

    fn wait_value(
        &self,
        expected: u32,
        cancel: &CancelSignal,
        deadline: Instant,
        stage: NetworkStage,
    ) -> Result<u32, UpdateCheckError> {
        loop {
            ensure_active(cancel, deadline)?;
            let remaining = deadline.saturating_duration_since(Instant::now());
            let timeout = u32::try_from(remaining.as_millis().max(1)).unwrap_or(u32::MAX);
            let handles = [self.event.as_raw_handle(), cancel.event()];
            let result = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout) };
            if result == WAIT_CANCELLED {
                return Err(UpdateCheckError::Cancelled);
            }
            if result == WAIT_OBJECT_0 {
                ensure_active(cancel, deadline)?;
                let status = self.status.load(Ordering::Acquire);
                if status == expected {
                    return Ok(self.value.load(Ordering::Acquire));
                }
                if status == WINHTTP_CALLBACK_STATUS_REQUEST_ERROR {
                    let code = self.error.load(Ordering::Relaxed);
                    return Err(network_error_code(stage, cancel, deadline, code));
                }
                return Err(UpdateCheckError::Transport);
            }
            if result != WAIT_TIMEOUT {
                return Err(network_error(stage, cancel, deadline));
            }
        }
    }
}

#[repr(C)]
struct WinHttpAsyncResult {
    api: usize,
    error: u32,
}

type WinHttpStatusCallback = unsafe extern "system" fn(HInternet, usize, u32, *mut c_void, u32);

unsafe extern "system" fn http_status_callback(
    _handle: HInternet,
    context: usize,
    status: u32,
    info: *mut c_void,
    info_length: u32,
) {
    if context == 0 {
        return;
    }
    let context = context as *const Completion;
    if status == WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING {
        // Release the strong reference reserved for the request context.
        // SAFETY: WinHTTP returns the context exactly once for HANDLE_CLOSING,
        // consuming the strong reference created by `Arc::into_raw`.
        unsafe {
            drop(Arc::from_raw(context));
        }
        return;
    }
    // SAFETY: non-closing callbacks run while the registered strong reference
    // keeps this `Completion` alive.
    let completion = unsafe { &*context };
    let mut published_status = status;
    match status {
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            let mut code = 0_u32;
            if !info.is_null()
                && usize::try_from(info_length).unwrap_or(0) >= mem::size_of::<WinHttpAsyncResult>()
            {
                // SAFETY: WinHTTP supplied a readable `WINHTTP_ASYNC_RESULT` at
                // `info`, and the length check above verifies its size.
                code = unsafe { info.cast::<WinHttpAsyncResult>().read_unaligned().error };
            }
            completion.error.store(code, Ordering::Relaxed);
        }
        WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE => {
            let value = if info.is_null()
                || usize::try_from(info_length).unwrap_or(0) < mem::size_of::<u32>()
            {
                0
            } else {
                // SAFETY: WinHTTP supplied a readable u32 at `info`, and the
                // length check above verifies its size.
                unsafe { info.cast::<u32>().read_unaligned() }
            };
            completion.value.store(value, Ordering::Relaxed);
        }
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE => {
            let length = usize::try_from(info_length).unwrap_or(usize::MAX);
            if length == 0 {
                completion.value.store(0, Ordering::Relaxed);
            } else if length <= READ_BUFFER_BYTES && info == completion.buffer_pointer() {
                completion
                    .value
                    .store(u32::try_from(length).unwrap_or(0), Ordering::Relaxed);
            } else {
                completion
                    .error
                    .store(ERROR_INVALID_DATA, Ordering::Relaxed);
                published_status = WINHTTP_CALLBACK_STATUS_REQUEST_ERROR;
            }
        }
        _ => {}
    }
    completion.status.store(published_status, Ordering::Release);
    // SAFETY: the completion owns a live event handle for its lifetime.
    unsafe {
        SetEvent(completion.event.as_raw_handle());
    }
}

// Sole owner of a WinHTTP handle. Closing it once initiates asynchronous
// teardown; only HANDLE_CLOSING releases the registered callback reference.
struct WinHttpHandle(*mut c_void);
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: this wrapper exclusively owns the live WinHTTP handle.
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

type HInternet = *mut c_void;

#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access_type: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> HInternet;
    fn WinHttpConnect(
        session: HInternet,
        server: *const u16,
        port: u16,
        reserved: u32,
    ) -> HInternet;
    fn WinHttpOpenRequest(
        connect: HInternet,
        verb: *const u16,
        object: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept_types: *const *const u16,
        flags: u32,
    ) -> HInternet;
    fn WinHttpSendRequest(
        request: HInternet,
        headers: *const u16,
        headers_length: u32,
        optional: *mut c_void,
        optional_length: u32,
        total_length: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: HInternet, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: HInternet,
        info_level: u32,
        name: *const u16,
        buffer: *mut c_void,
        buffer_length: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(
        request: HInternet,
        buffer: *mut c_void,
        bytes_to_read: u32,
        bytes_read: *mut u32,
    ) -> i32;
    fn WinHttpSetTimeouts(
        session: HInternet,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: HInternet, option: u32, buffer: *const c_void, length: u32) -> i32;
    fn WinHttpCloseHandle(handle: HInternet) -> i32;
    fn WinHttpSetStatusCallback(
        handle: HInternet,
        callback: Option<WinHttpStatusCallback>,
        notification_flags: u32,
        reserved: usize,
    ) -> usize;
    fn WinHttpQueryDataAvailable(request: HInternet, bytes_available: *mut u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
    fn CreateEventW(
        attributes: *const c_void,
        manual_reset: i32,
        initial_state: i32,
        name: *const u16,
    ) -> *mut c_void;
    fn ResetEvent(event: *mut c_void) -> i32;
    fn SetEvent(event: *mut c_void) -> i32;
    fn WaitForMultipleObjects(
        handle_count: u32,
        handles: *const *mut c_void,
        wait_all: i32,
        milliseconds: u32,
    ) -> u32;
    fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
    fn FormatMessageW(
        flags: u32,
        source: *const c_void,
        message_id: u32,
        language_id: u32,
        buffer: *mut u16,
        size: u32,
        arguments: *const *mut c_void,
    ) -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn release_url_parser_only_accepts_https() {
        assert!(parse_https_url("http://example.com/releases").is_err());
        assert_eq!(
            parse_https_url("https://dvda.maphymistry.com/releases/latest").unwrap(),
            (
                "dvda.maphymistry.com".into(),
                443,
                "/releases/latest".into()
            )
        );
        assert_eq!(
            parse_https_url("https://example.com:444/releases")
                .unwrap()
                .1,
            444
        );
        assert!(parse_https_url("https://user@example.com/releases").is_err());
        assert!(parse_https_url("https://example.com:0/releases").is_err());
        assert!(parse_https_url("https://example.com?evil=1").is_err());
        assert!(parse_https_url("https://example.com\\evil").is_err());
    }

    #[test]
    fn a_cancelled_or_expired_check_exits_before_network_setup() {
        let cancelled = CancelSignal::new().unwrap();
        cancelled.cancel();
        assert!(matches!(
            check_with_timeout(&cancelled, CHECK_TIMEOUT),
            Err(UpdateCheckError::Cancelled)
        ));
        let active = CancelSignal::new().unwrap();
        assert!(matches!(
            check_with_timeout(&active, Duration::ZERO),
            Err(UpdateCheckError::Timeout)
        ));
    }

    #[test]
    fn configured_response_timeout_never_exceeds_remaining_budget() {
        let active = CancelSignal::new().unwrap();
        let short = Instant::now() + Duration::from_millis(250);
        let timeout = remaining_timeout_ms(&active, short).unwrap();
        assert!((1..=250).contains(&timeout));
        let long = Instant::now() + Duration::from_secs(60);
        assert_eq!(
            remaining_timeout_ms(&active, long).unwrap(),
            i32::try_from(CHECK_TIMEOUT.as_millis()).unwrap()
        );
        assert!(matches!(
            remaining_timeout_ms(&active, Instant::now()),
            Err(UpdateCheckError::Timeout)
        ));
    }

    #[test]
    fn cancellation_interrupts_an_async_wait_before_the_deadline() {
        let cancel = CancelSignal::new().unwrap();
        let completion = Completion::new(&cancel, Instant::now() + Duration::from_secs(5)).unwrap();
        let flag = cancel.clone();
        let signal = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(25));
            flag.cancel();
        });
        completion.arm();
        let started = Instant::now();
        let result = completion.wait(
            WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE,
            &cancel,
            Instant::now() + Duration::from_secs(5),
            NetworkStage::ReceiveResponse,
        );
        signal.join().unwrap();
        assert!(matches!(result, Err(UpdateCheckError::Cancelled)));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn async_callback_publishes_request_errors_before_waking_the_waiter() {
        let cancel = CancelSignal::new().unwrap();
        let completion = Completion::new(&cancel, Instant::now() + Duration::from_secs(2)).unwrap();
        completion.arm();
        let mut failure = WinHttpAsyncResult {
            api: 3,
            error: ERROR_WINHTTP_TIMEOUT,
        };
        let context = ptr::from_mut(&mut failure).cast::<c_void>();
        unsafe {
            http_status_callback(
                ptr::null_mut(),
                ptr::from_ref(&completion) as usize,
                WINHTTP_CALLBACK_STATUS_REQUEST_ERROR,
                context,
                u32::try_from(size_of::<WinHttpAsyncResult>()).unwrap(),
            );
        }
        let result = completion.wait(
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            &cancel,
            Instant::now() + Duration::from_secs(2),
            NetworkStage::ReadResponse,
        );
        assert!(matches!(result, Err(UpdateCheckError::Timeout)));

        let deadline = Instant::now() + Duration::from_secs(2);
        assert!(matches!(
            network_error_code(NetworkStage::SendRequest, &cancel, deadline, 0),
            UpdateCheckError::Transport
        ));
        assert!(matches!(
            network_error_code(NetworkStage::SendRequest, &cancel, deadline, 0x8009_0326),
            UpdateCheckError::Network {
                code: Some(0x8009_0326),
                ..
            }
        ));
    }

    #[test]
    fn handle_closing_releases_the_owned_callback_context() {
        let completion = Arc::new(
            Completion::new(
                &CancelSignal::new().unwrap(),
                Instant::now() + Duration::from_secs(2),
            )
            .unwrap(),
        );
        let raw = Arc::into_raw(Arc::clone(&completion));
        unsafe {
            http_status_callback(
                ptr::null_mut(),
                raw as usize,
                WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING,
                ptr::null_mut(),
                0,
            );
        }
        assert_eq!(Arc::strong_count(&completion), 1);
    }

    #[test]
    fn read_completion_reports_payload_length_and_rejects_foreign_buffers() {
        let cancel = CancelSignal::new().unwrap();
        let completion = Completion::new(&cancel, Instant::now() + Duration::from_secs(2)).unwrap();
        let mut payload = [9_u8, 0, 0, 0, 7, 8];
        completion.arm();
        unsafe {
            http_status_callback(
                ptr::null_mut(),
                ptr::from_ref(&completion) as usize,
                WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
                payload.as_mut_ptr().cast(),
                u32::try_from(payload.len()).unwrap(),
            );
        }
        let result = completion.wait_value(
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            &cancel,
            Instant::now() + Duration::from_secs(2),
            NetworkStage::ReadResponse,
        );
        assert!(matches!(
            result,
            Err(UpdateCheckError::Network { code: Some(13), .. })
        ));

        completion.arm();
        let buffer = completion.buffer_pointer().cast::<u8>();
        unsafe {
            ptr::copy_nonoverlapping(payload.as_ptr(), buffer, payload.len());
            http_status_callback(
                ptr::null_mut(),
                ptr::from_ref(&completion) as usize,
                WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
                buffer.cast(),
                u32::try_from(payload.len()).unwrap(),
            );
        }
        assert_eq!(
            completion
                .wait_value(
                    WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
                    &cancel,
                    Instant::now() + Duration::from_secs(2),
                    NetworkStage::ReadResponse,
                )
                .unwrap(),
            u32::try_from(payload.len()).unwrap()
        );
        assert_eq!(completion.read_bytes(payload.len()), payload);
    }

    #[test]
    fn winhttp_errors_use_the_winhttp_message_table() {
        let detail = network_error_detail(ERROR_WINHTTP_TIMEOUT);
        assert!(detail.starts_with("12002: "));
        assert!(detail.len() > "12002: ".len());
        assert_ne!(
            detail,
            std::io::Error::from_raw_os_error(i32::from_ne_bytes(
                ERROR_WINHTTP_TIMEOUT.to_ne_bytes()
            ))
            .to_string()
        );
    }

    #[test]
    fn update_server_http_rate_limit_and_timeout_errors_are_localized() {
        let errors = [
            UpdateCheckError::Http(403),
            UpdateCheckError::Http(429),
            UpdateCheckError::Http(503),
            UpdateCheckError::Timeout,
            UpdateCheckError::Cancelled,
            UpdateCheckError::ResponseTooLarge,
            UpdateCheckError::InvalidUtf8,
            UpdateCheckError::Update(UpdateError::InvalidAsset),
        ];
        for error in errors {
            for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
                let message = error.localized(lang);
                assert_ne!(message.trim(), "");
            }
        }
        let rate = UpdateCheckError::Http(429).localized(Lang::En);
        assert!(rate.contains("429"));
        assert!(rate.contains("rate-limited"));
        assert!(rate.contains("update server"));
        let denied = UpdateCheckError::Http(403).localized(Lang::En);
        assert!(denied.contains("403"));
        assert!(denied.contains("update server"));
        for error in [UpdateCheckError::Http(403), UpdateCheckError::Http(429)] {
            for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
                assert!(!error.localized(lang).contains("GitHub"));
            }
        }
        assert!(
            UpdateCheckError::Http(503)
                .localized(Lang::Ko)
                .contains("HTTP 503 응답")
        );
        assert!(
            UpdateCheckError::Cancelled
                .localized(Lang::Ja)
                .contains("キャンセル")
        );
    }

    #[test]
    fn release_notes_are_extracted_from_json_and_rendered_as_plain_text() {
        let body = "## Changes\r\n- Fixed display\r\n\nlet foo_bar = 1;\nNext <value>\n";
        let response = json!({
            "tag_name": "v9.0",
            "draft": false,
            "prerelease": false,
            "assets": [],
            "body": body
        })
        .to_string();
        assert_eq!(
            release_notes(&response),
            "Changes\n• Fixed display\n\nlet foo_bar = 1;\nNext <value>"
        );
        assert_eq!(release_notes(r#"{"body":null}"#), "");
        assert_eq!(release_notes("not json"), "");
    }

    #[test]
    fn plain_text_removes_controls_and_direction_overrides() {
        let text = markdown_to_plain_text("# Title\n* foo_bar\u{202e}\u{0007}");
        assert_eq!(text, "Title\n• foo_bar");
        assert!(!text.contains('\u{202e}'));
    }

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "dvda-update-test-{label}-{}-{stamp}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn release_update(sha256: Option<String>) -> Update {
        Update {
            version: "v1.3".into(),
            download_url: "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe".into(),
            size: Some(MIN_EXECUTABLE_BYTES),
            sha256,
        }
    }

    #[test]
    fn download_validation_expands_pinned_urls_and_requires_a_sha256_digest() {
        let digest = "ab".repeat(32);
        let update = release_update(Some(digest.to_ascii_uppercase()));
        let (urls, filename) = validate_download_request(&update).unwrap();
        assert_eq!(filename, "DVD-Audio-Maker-v1.3-win-x64.exe");
        assert_eq!(
            urls,
            vec![
                format!(
                    "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{filename}"
                ),
                format!(
                    "https://gh-proxy.com/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{filename}"
                ),
                format!(
                    "https://gh-proxy.org/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{filename}"
                ),
                format!("https://dvda.maphymistry.com/releases/download/v1.3/{filename}"),
            ]
        );
        assert_eq!(normalized_download_sha256(&update).unwrap(), digest);
        let mirror = Update {
            download_url: format!(
                "https://gh-proxy.org/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{filename}"
            ),
            ..update.clone()
        };
        assert_eq!(
            validate_download_request(&mirror).unwrap(),
            (urls.clone(), filename.clone())
        );
        let fallback = Update {
            download_url: format!("https://dvda.maphymistry.com/releases/download/v1.3/{filename}"),
            ..update.clone()
        };
        assert_eq!(
            validate_download_request(&fallback).unwrap(),
            (urls, filename)
        );

        for url in [
            "http://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/latest",
            "https://github.com.evil.invalid/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://updates.maphymistry.com/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://dvda.maphymistry.com/releases/download/v1.3/app.exe",
        ] {
            let mut invalid = update.clone();
            invalid.download_url = url.into();
            assert!(matches!(
                validate_download_request(&invalid),
                Err(UpdateDownloadError::InvalidUrl)
            ));
        }
        assert!(matches!(
            validate_download_request(&release_update(None)),
            Err(UpdateDownloadError::MissingSha256)
        ));
        for malformed in ["abc".to_owned(), "g".repeat(64), "a".repeat(65)] {
            assert!(matches!(
                validate_download_request(&release_update(Some(malformed))),
                Err(UpdateDownloadError::InvalidSha256)
            ));
        }
        let mut oversized = update;
        oversized.size = Some(MAX_DOWNLOAD_BYTES + 1);
        assert!(matches!(
            validate_download_request(&oversized),
            Err(UpdateDownloadError::TooLarge)
        ));
    }

    #[test]
    fn github_redirects_only_allow_pinned_asset_hosts_and_targets() {
        assert_eq!(
            validate_github_redirect_url(
                "https://release-assets.githubusercontent.com/github-production-release-asset/123?sig=abc&se=1"
            ),
            Some((
                "release-assets.githubusercontent.com".into(),
                443,
                "/github-production-release-asset/123?sig=abc&se=1".into(),
            ))
        );
        assert_eq!(
            validate_github_redirect_url(
                "HTTPS://objects.githubusercontent.com:443/path/file.bin?x=1"
            ),
            Some((
                "objects.githubusercontent.com".into(),
                443,
                "/path/file.bin?x=1".into(),
            ))
        );
        for rejected in [
            "http://release-assets.githubusercontent.com/path",
            "https://example.com/path",
            "https://release-assets.githubusercontent.com.evil.invalid/path",
            "https://sub.release-assets.githubusercontent.com/path",
            "https://release-assets.githubusercontent.com:444/path",
            "https://release-assets.githubusercontent.com:0443/path",
            "https://release-assets.githubusercontent.com./path",
            "https://user@release-assets.githubusercontent.com/path",
            "https://release-assets.githubusercontent.com/path#fragment",
            "https://release-assets.githubusercontent.com/path\\evil",
            "https://release-assets.githubusercontent.com/",
            "https://release-assets.githubusercontent.com",
            "https://release-assets.githubusercontent.com/path with space",
            "https://release-assets.githubusercontent.com/path\tcontrol",
            "https://192.0.2.1/path",
            "https://RELEASE-ASSETS.GITHUBUSERCONTENT.COM/path",
        ] {
            assert_eq!(
                validate_github_redirect_url(rejected),
                None,
                "accepted: {rejected}"
            );
        }
    }

    #[test]
    fn fallback_budgets_and_error_classification_are_bounded() {
        assert_eq!(CHECK_TIMEOUT, Duration::from_secs(27));
        assert_eq!(
            CHECK_ATTEMPT_BUDGETS,
            [
                Duration::from_secs(5),
                Duration::from_secs(6),
                Duration::from_secs(6),
                Duration::from_secs(10),
            ]
        );
        assert_eq!(
            DOWNLOAD_TIER_TIMEOUTS,
            [
                Duration::from_secs(8),
                Duration::from_secs(10),
                Duration::from_secs(10),
                Duration::from_secs(15),
            ]
        );
        let now = Instant::now();
        let overall = now + Duration::from_secs(7);
        assert_eq!(
            attempt_deadline(now, overall, Duration::from_secs(5)),
            now + Duration::from_secs(5)
        );
        assert_eq!(
            attempt_deadline(now, overall, Duration::from_secs(10)),
            overall
        );

        assert!(is_terminal_check_error(&UpdateCheckError::Cancelled));
        assert!(is_terminal_check_error(&UpdateCheckError::Update(
            UpdateError::InvalidCurrentVersion
        )));
        for error in [
            UpdateCheckError::Timeout,
            UpdateCheckError::Transport,
            UpdateCheckError::Http(500),
            UpdateCheckError::ResponseTooLarge,
            UpdateCheckError::InvalidUtf8,
            UpdateCheckError::Update(UpdateError::InvalidResponse),
            UpdateCheckError::Update(UpdateError::InvalidReleaseVersion),
            UpdateCheckError::Update(UpdateError::InvalidAsset),
        ] {
            assert!(!is_terminal_check_error(&error));
        }

        assert!(stops_download_fallback(&UpdateDownloadError::Cancelled));
        assert!(stops_download_fallback(&UpdateDownloadError::Io(
            "disk full".into()
        )));
        for error in [
            UpdateDownloadError::InvalidUrl,
            UpdateDownloadError::Timeout,
            UpdateDownloadError::Http(302),
            UpdateDownloadError::Transport,
            UpdateDownloadError::HashMismatch,
            UpdateDownloadError::SizeMismatch {
                expected: 1,
                actual: 2,
            },
            UpdateDownloadError::NotWindowsExecutable,
        ] {
            assert!(!stops_download_fallback(&error));
        }
        for status in [301, 302, 303, 307, 308] {
            assert!(is_github_redirect_status(status));
        }
        for status in [200, 300, 304, 305, 306, 309, 404] {
            assert!(!is_github_redirect_status(status));
        }
    }

    #[test]
    fn cancelled_download_exits_before_network_setup() {
        let cancel = CancelSignal::new().unwrap();
        cancel.cancel();
        let update = release_update(Some("ab".repeat(32)));
        let result = download_update(&update, &cancel, |_| {});
        assert!(matches!(result, Err(UpdateDownloadError::Cancelled)));
    }

    #[test]
    fn verification_checks_minimum_size_pe_magic_size_and_sha256() {
        let mut bytes = vec![0_u8; usize::try_from(MIN_EXECUTABLE_BYTES).unwrap()];
        bytes[..2].copy_from_slice(b"MZ");
        let digest = dvda_core::updates::sha256_hex(&bytes);
        assert!(
            verify_download_integrity(
                u64::try_from(bytes.len()).unwrap(),
                &bytes[..2],
                Some(u64::try_from(bytes.len()).unwrap()),
                &digest,
                &digest.to_ascii_uppercase(),
            )
            .is_ok()
        );
        assert!(matches!(
            verify_download_integrity(
                MIN_EXECUTABLE_BYTES - 1,
                b"MZ",
                Some(MIN_EXECUTABLE_BYTES - 1),
                &digest,
                &digest,
            ),
            Err(UpdateDownloadError::TooSmall)
        ));
        assert!(matches!(
            verify_download_integrity(MIN_EXECUTABLE_BYTES, b"PK", None, &digest, &digest,),
            Err(UpdateDownloadError::NotWindowsExecutable)
        ));
        assert!(matches!(
            verify_download_integrity(
                MIN_EXECUTABLE_BYTES,
                b"MZ",
                Some(MIN_EXECUTABLE_BYTES + 1),
                &digest,
                &digest,
            ),
            Err(UpdateDownloadError::SizeMismatch { .. })
        ));
        assert!(matches!(
            verify_download_integrity(
                MIN_EXECUTABLE_BYTES,
                b"MZ",
                Some(MIN_EXECUTABLE_BYTES),
                &digest,
                &"0".repeat(64),
            ),
            Err(UpdateDownloadError::HashMismatch)
        ));
    }

    #[test]
    fn staging_files_are_created_exclusively_in_the_requested_directory() {
        let directory = TestDir::new("stage");
        let (first, first_file) = create_temp_file_in(directory.path()).unwrap();
        let (second, second_file) = create_temp_file_in(directory.path()).unwrap();
        assert_ne!(first, second);
        assert_eq!(first.parent(), Some(directory.path()));
        assert_eq!(second.parent(), Some(directory.path()));
        assert!(first_file.metadata().unwrap().is_file());
        assert!(second_file.metadata().unwrap().is_file());
        drop(first_file);
        drop(second_file);
        fs::remove_file(first).unwrap();
        fs::remove_file(second).unwrap();
    }

    #[test]
    fn staged_image_is_checked_again_and_locked_against_writes() {
        let directory = TestDir::new("verify-staged");
        let (path, output) = create_temp_file_in(directory.path()).unwrap();
        assert!(File::open(&path).is_err());
        drop(output);
        let mut bytes = vec![0; READ_BUFFER_BYTES];
        bytes[..2].copy_from_slice(b"MZ");
        let digest = dvda_core::updates::sha256_hex(&bytes);
        fs::write(&path, &bytes).unwrap();
        let verified = verify_staged_file(&path, &digest).unwrap();
        assert!(File::options().write(true).open(&path).is_err());
        drop(verified);
        bytes[2] = 1;
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            verify_staged_file(&path, &digest),
            Err(UpdateDownloadError::HashMismatch)
        ));
        bytes[0] = 0;
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            verify_staged_file(&path, &digest),
            Err(UpdateDownloadError::NotWindowsExecutable)
        ));
    }

    #[test]
    fn saved_download_name_uses_numeric_suffixes_without_overwriting() {
        let directory = TestDir::new("downloads");
        let base = saved_download_base_name("v1.3");
        let architecture = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x64"
        };
        assert_eq!(base, format!("DVD-Audio-Maker-v1.3-win-{architecture}"));
        assert_eq!(
            current_release_filename(),
            format!("{}.exe", saved_download_base_name(&display_version()))
        );
        let first = directory.path().join(format!("{base}.exe"));
        fs::write(&first, b"existing").unwrap();
        let cancel = CancelSignal::new().unwrap();
        let save = |version| {
            let (path, file) = create_temp_file_in(directory.path()).unwrap();
            drop(file);
            save_download(
                TempFileGuard::new(&path),
                directory.path(),
                version,
                "",
                &cancel,
            )
        };
        let second = save("v1.3").unwrap().keep();
        assert_eq!(second, directory.path().join(format!("{base}-1.exe")));
        let third = save("v1.3").unwrap().keep();
        assert_eq!(third, directory.path().join(format!("{base}-2.exe")));
        assert_eq!(fs::read(&first).unwrap(), b"existing");
        let pending = save("v3").unwrap();
        let pending_path = pending.path.clone();
        drop(DownloadOutcome::SavedReadOnly(pending));
        assert!(!pending_path.exists());
        let sanitized = save("../v2...3").unwrap().keep();
        cancel.cancel();
        assert!(matches!(save("v4"), Err(UpdateDownloadError::Cancelled)));
        assert_eq!(sanitized.parent(), Some(directory.path()));
        assert!(
            !sanitized
                .file_name()
                .unwrap()
                .to_string_lossy()
                .contains('/')
        );
        assert!(
            !sanitized
                .file_name()
                .unwrap()
                .to_string_lossy()
                .contains("..")
        );
    }

    #[test]
    fn versioned_release_exe_names_are_recognized_case_insensitively() {
        for accepted in [
            "DVD-Audio-Maker-v1.3-win-x64.exe",
            "DVD-Audio-Maker-v1.3.4-win-x64.exe",
            "DVD-Audio-Maker-1.3.4-win-arm64.exe",
            "DVD-Audio-Maker-v1.3-x64.exe",
            "DVD-Audio-Maker-v1.3-arm64.exe",
            "dvd-audio-maker-V1.3.4-WIN-X64.EXE",
            "DVD-Audio-Maker-v1.3.4-win-x64 (1).exe",
            "DVD-Audio-Maker-v1.3.4-win-x64-12.exe",
            "DVD-Audio-Maker-v1.3.4-win-arm64 (3).exe",
        ] {
            assert!(
                is_versioned_release_exe_name(accepted),
                "rejected: {accepted}"
            );
        }
        for rejected in [
            "DVD-Audio-Maker.exe",
            "dvda-desktop.exe",
            "MyTool.exe",
            "DVD-Audio-Maker-v1.3-win-x64-extra.exe",
            "DVD-Audio-Maker-custom-win-x64.exe",
            "DVD-Audio-Maker-v1-win-x64.exe",
            "DVD-Audio-Maker-v1.3.4.5-win-x64.exe",
            "DVD-Audio-Maker-v1.3-win-x64 (x).exe",
            "DVD-Audio-Maker-v1.3-win-x64 (1).txt",
        ] {
            assert!(
                !is_versioned_release_exe_name(rejected),
                "accepted: {rejected}"
            );
        }
    }

    #[test]
    fn install_target_renames_versioned_release_names_and_preserves_custom_names() {
        let directory = Path::new("C:\\Program Files\\DVD-Audio-Maker");
        let versioned = directory.join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        assert_eq!(
            resolve_install_target_exe(&versioned, "DVD-Audio-Maker-v1.3.4-win-x64.exe"),
            directory.join("DVD-Audio-Maker-v1.3.4-win-x64.exe")
        );
        for custom in ["DVD-Audio-Maker.exe", "dvda-desktop.exe", "MyApp.exe"] {
            let current = directory.join(custom);
            assert_eq!(
                resolve_install_target_exe(&current, "DVD-Audio-Maker-v1.3.4-win-x64.exe"),
                current
            );
        }
        for invalid in [
            "",
            "DVD-Audio-Maker.txt",
            "../DVD-Audio-Maker-v1.3.4-win-x64.exe",
            "sub\\DVD-Audio-Maker-v1.3.4-win-x64.exe",
            "C:DVD-Audio-Maker-v1.3.4-win-x64.exe",
            "DVD-Audio-Maker..v1.3.4.exe",
        ] {
            assert_eq!(
                resolve_install_target_exe(&versioned, invalid),
                versioned,
                "accepted: {invalid}"
            );
        }
    }

    #[test]
    fn applying_staged_update_backs_up_target_and_passes_language_to_launcher() {
        let directory = TestDir::new("apply-ok");
        let target = directory.path().join("DVD-Audio-Maker.exe");
        let staged = directory.path().join("staged.tmp");
        fs::write(&target, b"old").unwrap();
        fs::write(&staged, b"new").unwrap();
        let mut launched = None;
        apply_staged_update_with_launcher(
            &staged,
            &target,
            &target,
            Some("ja"),
            |exe, language| {
                launched = Some((exe.to_path_buf(), language.map(str::to_owned)));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(fs::read(executable_backup_path(&target)).unwrap(), b"old");
        assert!(!staged.exists());
        assert_eq!(launched, Some((target, Some("ja".into()))));
    }

    #[test]
    fn applying_staged_update_restores_target_when_staged_rename_fails() {
        let directory = TestDir::new("apply-rename-fail");
        let target = directory.path().join("DVD-Audio-Maker.exe");
        let staged = directory.path().join("missing.tmp");
        fs::write(&target, b"old").unwrap();
        let result =
            apply_staged_update_with_launcher(&staged, &target, &target, None, |_, _| Ok(()));
        assert!(result.is_err());
        assert_eq!(fs::read(&target).unwrap(), b"old");
        assert!(!executable_backup_path(&target).exists());
        assert!(!staged.exists());
    }

    #[test]
    fn applying_staged_update_rolls_back_when_relaunch_fails() {
        let directory = TestDir::new("apply-launch-fail");
        let target = directory.path().join("DVD-Audio-Maker.exe");
        let staged = directory.path().join("staged.tmp");
        fs::write(&target, b"old").unwrap();
        fs::write(&staged, b"new").unwrap();
        let result = apply_staged_update_with_launcher(&staged, &target, &target, None, |_, _| {
            Err("boom".into())
        });
        assert!(result.unwrap_err().contains("boom"));
        assert_eq!(fs::read(&target).unwrap(), b"old");
        assert_eq!(fs::read(&staged).unwrap(), b"new");
        assert!(!executable_backup_path(&target).exists());
    }

    #[test]
    fn applying_staged_update_replaces_a_stale_regular_backup_only() {
        let directory = TestDir::new("apply-stale");
        let target = directory.path().join("DVD-Audio-Maker.exe");
        let staged = directory.path().join("staged.tmp");
        let backup = executable_backup_path(&target);
        fs::write(&target, b"old").unwrap();
        fs::write(&staged, b"new").unwrap();
        fs::write(&backup, b"stale").unwrap();
        apply_staged_update_with_launcher(&staged, &target, &target, None, |_, _| Ok(())).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(fs::read(&backup).unwrap(), b"old");

        let directory = TestDir::new("apply-dir-backup");
        let target = directory.path().join("DVD-Audio-Maker.exe");
        let staged = directory.path().join("staged.tmp");
        let backup = executable_backup_path(&target);
        fs::write(&target, b"old").unwrap();
        fs::write(&staged, b"new").unwrap();
        fs::create_dir(&backup).unwrap();
        assert!(
            apply_staged_update_with_launcher(&staged, &target, &target, None, |_, _| Ok(()))
                .is_err()
        );
        assert_eq!(fs::read(&target).unwrap(), b"old");
        assert_eq!(fs::read(&staged).unwrap(), b"new");
        assert!(backup.is_dir());
    }

    #[test]
    fn applying_staged_update_renames_versioned_exe_and_replaces_existing_target() {
        let directory = TestDir::new("apply-cross-name");
        let current = directory.path().join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        let install = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        let staged = directory.path().join("staged.tmp");
        let backup = executable_backup_path(&install);
        let displaced = executable_displaced_path(&install);
        fs::write(&current, b"running").unwrap();
        fs::write(&install, b"existing").unwrap();
        fs::write(&displaced, b"stale").unwrap();
        fs::write(&staged, b"new").unwrap();
        let mut launched = None;
        apply_staged_update_with_launcher(
            &staged,
            &current,
            &install,
            Some("ko"),
            |exe, language| {
                launched = Some((exe.to_path_buf(), language.map(str::to_owned)));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(fs::read(&install).unwrap(), b"new");
        assert_eq!(fs::read(&backup).unwrap(), b"running");
        assert!(!current.exists());
        assert!(!staged.exists());
        assert!(!displaced.exists());
        assert_eq!(launched, Some((install, Some("ko".into()))));
    }

    #[test]
    fn applying_staged_update_rejects_non_regular_existing_target_before_touching_current() {
        let directory = TestDir::new("apply-cross-dir");
        let current = directory.path().join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        let install = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        let staged = directory.path().join("staged.tmp");
        fs::write(&current, b"running").unwrap();
        fs::create_dir(&install).unwrap();
        fs::write(&staged, b"new").unwrap();
        let result =
            apply_staged_update_with_launcher(&staged, &current, &install, None, |_, _| Ok(()));
        assert!(result.is_err());
        assert_eq!(fs::read(&current).unwrap(), b"running");
        assert!(install.is_dir());
        assert_eq!(fs::read(&staged).unwrap(), b"new");
        assert!(!executable_backup_path(&install).exists());
        assert!(!executable_displaced_path(&install).exists());
    }

    #[test]
    fn applying_staged_update_restores_displaced_target_when_staged_rename_fails() {
        let directory = TestDir::new("apply-cross-rename-fail");
        let current = directory.path().join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        let install = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        let staged = directory.path().join("missing.tmp");
        fs::write(&current, b"running").unwrap();
        fs::write(&install, b"existing").unwrap();
        let result =
            apply_staged_update_with_launcher(&staged, &current, &install, None, |_, _| Ok(()));
        assert!(result.is_err());
        assert_eq!(fs::read(&current).unwrap(), b"running");
        assert_eq!(fs::read(&install).unwrap(), b"existing");
        assert!(!executable_backup_path(&install).exists());
        assert!(!executable_displaced_path(&install).exists());
        assert!(!staged.exists());
    }

    #[test]
    fn applying_staged_update_restores_displaced_target_when_relaunch_fails() {
        let directory = TestDir::new("apply-cross-launch-fail");
        let current = directory.path().join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        let install = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        let staged = directory.path().join("staged.tmp");
        fs::write(&current, b"running").unwrap();
        fs::write(&install, b"existing").unwrap();
        fs::write(&staged, b"new").unwrap();
        let result =
            apply_staged_update_with_launcher(&staged, &current, &install, None, |_, _| {
                Err("boom".into())
            });
        assert!(result.unwrap_err().contains("boom"));
        assert_eq!(fs::read(&current).unwrap(), b"running");
        assert_eq!(fs::read(&install).unwrap(), b"existing");
        assert_eq!(fs::read(&staged).unwrap(), b"new");
        assert!(!executable_backup_path(&install).exists());
        assert!(!executable_displaced_path(&install).exists());
    }

    #[test]
    fn legacy_in_place_rename_moves_running_exe_and_backup_for_versioned_names() {
        let directory = TestDir::new("legacy-rename-ok");
        let current = directory.path().join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        let desired = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        let old_backup = executable_backup_path(&current);
        let moved_backup = executable_backup_path(&desired);
        let profile = PathBuf::from("profile.json");
        fs::write(&current, b"current").unwrap();
        fs::write(&old_backup, b"older").unwrap();
        let mut launched = None;
        let renamed = finalize_legacy_in_place_rename_with_launcher(
            &current,
            &desired,
            Some(&profile),
            Some("ja"),
            |exe, profile_arg, language| {
                launched = Some((
                    exe.to_path_buf(),
                    profile_arg.map(Path::to_path_buf),
                    language.map(str::to_owned),
                ));
                Ok(())
            },
        );
        assert!(renamed);
        assert!(!current.exists());
        assert_eq!(fs::read(&desired).unwrap(), b"current");
        assert!(!old_backup.exists());
        assert_eq!(fs::read(&moved_backup).unwrap(), b"older");
        assert_eq!(launched, Some((desired, Some(profile), Some("ja".into()))));
    }

    #[test]
    fn legacy_in_place_rename_requires_existing_backup_and_missing_target() {
        let directory = TestDir::new("legacy-rename-guards");
        let current = directory.path().join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        let desired = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        fs::write(&current, b"current").unwrap();
        let mut called = false;
        let no_backup = finalize_legacy_in_place_rename_with_launcher(
            &current,
            &desired,
            None,
            None,
            |_, _, _| {
                called = true;
                Ok(())
            },
        );
        assert!(!no_backup);
        assert!(!called);
        assert_eq!(fs::read(&current).unwrap(), b"current");
        assert!(!desired.exists());

        let old_backup = executable_backup_path(&current);
        fs::write(&old_backup, b"older").unwrap();
        fs::write(&desired, b"existing").unwrap();
        let target_exists = finalize_legacy_in_place_rename_with_launcher(
            &current,
            &desired,
            None,
            None,
            |_, _, _| {
                called = true;
                Ok(())
            },
        );
        assert!(!target_exists);
        assert!(!called);
        assert_eq!(fs::read(&current).unwrap(), b"current");
        assert_eq!(fs::read(&desired).unwrap(), b"existing");
        assert_eq!(fs::read(&old_backup).unwrap(), b"older");
    }

    #[test]
    fn legacy_in_place_rename_ignores_unversioned_exe_names() {
        let directory = TestDir::new("legacy-rename-custom");
        let current = directory.path().join("DVD-Audio-Maker.exe");
        let desired = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        let old_backup = executable_backup_path(&current);
        fs::write(&current, b"current").unwrap();
        fs::write(&old_backup, b"older").unwrap();
        let renamed = finalize_legacy_in_place_rename_with_launcher(
            &current,
            &desired,
            None,
            None,
            |_, _, _| Ok(()),
        );
        assert!(!renamed);
        assert_eq!(fs::read(&current).unwrap(), b"current");
        assert_eq!(fs::read(&old_backup).unwrap(), b"older");
        assert!(!desired.exists());
    }

    #[test]
    fn legacy_in_place_rename_rolls_back_when_launch_fails() {
        let directory = TestDir::new("legacy-rename-launch-fail");
        let current = directory.path().join("DVD-Audio-Maker-v1.3.3-win-x64.exe");
        let desired = directory.path().join("DVD-Audio-Maker-v1.3.4-win-x64.exe");
        let old_backup = executable_backup_path(&current);
        let moved_backup = executable_backup_path(&desired);
        fs::write(&current, b"current").unwrap();
        fs::write(&old_backup, b"older").unwrap();
        let renamed = finalize_legacy_in_place_rename_with_launcher(
            &current,
            &desired,
            None,
            None,
            |_, _, _| Err("boom".into()),
        );
        assert!(!renamed);
        assert_eq!(fs::read(&current).unwrap(), b"current");
        assert_eq!(fs::read(&old_backup).unwrap(), b"older");
        assert!(!desired.exists());
        assert!(!moved_backup.exists());
    }

    #[test]
    fn replaced_executable_cleanup_only_targets_regular_old_files() {
        let directory = TestDir::new("cleanup");
        let target = directory.path().join("DVD-Audio-Maker.exe");
        let backup = executable_backup_path(&target);
        let displaced = executable_displaced_path(&target);
        assert_eq!(
            backup.file_name().unwrap(),
            "DVD-Audio-Maker.exe.dvda-update.old"
        );
        assert_eq!(
            displaced.file_name().unwrap(),
            "DVD-Audio-Maker.exe.dvda-update.prev"
        );
        assert_eq!(regular_backup_path(&target), None);
        assert_eq!(regular_displaced_path(&target), None);
        fs::write(&backup, b"old").unwrap();
        assert_eq!(regular_backup_path(&target), Some(backup.clone()));
        assert!(remove_file_with_retries(
            &backup,
            2,
            Duration::from_millis(1)
        ));
        assert!(!backup.exists());
        fs::create_dir(&backup).unwrap();
        assert_eq!(regular_backup_path(&target), None);
        fs::write(&displaced, b"old").unwrap();
        assert_eq!(regular_displaced_path(&target), Some(displaced.clone()));
        assert!(remove_file_with_retries(
            &displaced,
            2,
            Duration::from_millis(1)
        ));
        assert!(!displaced.exists());
        fs::create_dir(&displaced).unwrap();
        assert_eq!(regular_displaced_path(&target), None);
    }

    #[test]
    fn download_operation_timeout_is_capped_at_thirty_seconds() {
        let cancel = CancelSignal::new().unwrap();
        let long_deadline = Instant::now() + DOWNLOAD_TIMEOUT;
        assert_eq!(download_timeout_ms(&cancel, long_deadline).unwrap(), 30_000);
        let short_deadline = Instant::now() + Duration::from_millis(250);
        let short = download_timeout_ms(&cancel, short_deadline).unwrap();
        assert!((1..=250).contains(&short));
    }

    #[test]
    fn download_errors_are_localized_for_every_language() {
        let errors = [
            UpdateDownloadError::InvalidUrl,
            UpdateDownloadError::MissingSha256,
            UpdateDownloadError::InvalidSha256,
            UpdateDownloadError::TooLarge,
            UpdateDownloadError::TooSmall,
            UpdateDownloadError::NotWindowsExecutable,
            UpdateDownloadError::SizeMismatch {
                expected: 10,
                actual: 12,
            },
            UpdateDownloadError::HashMismatch,
            UpdateDownloadError::Timeout,
            UpdateDownloadError::Cancelled,
            UpdateDownloadError::Http(503),
            UpdateDownloadError::Transport,
            UpdateDownloadError::Network {
                stage: NetworkStage::ReadResponse,
                code: Some(12_002),
                detail: "timed out".into(),
            },
            UpdateDownloadError::Io("disk full".into()),
        ];
        for error in &errors {
            for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
                assert_ne!(error.localized(lang).trim(), "");
            }
        }
        let missing = UpdateDownloadError::MissingSha256.localized(Lang::En);
        assert!(missing.contains("SHA-256"));
        assert!(missing.contains("cannot be installed automatically"));
        assert!(
            UpdateDownloadError::SizeMismatch {
                expected: 10,
                actual: 12,
            }
            .localized(Lang::En)
            .contains("expected 10 bytes, got 12")
        );
    }
}
