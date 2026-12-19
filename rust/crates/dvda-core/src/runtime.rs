//! Required runtime files embedded in the GUI; on Android the native
//! components are linked statically, so packing and extraction are unavailable.
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();

/// Directory holding the embedded menu runtime assets, if initialized.
#[must_use]
pub fn menu_native_dir() -> Option<&'static Path> {
    DIRECTORY.get().map(PathBuf::as_path)
}

#[cfg(not(windows))]
pub fn directory() -> Option<&'static Path> {
    Some(
        DIRECTORY
            .get_or_init(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|path| path.parent().map(Path::to_owned))
                    .unwrap_or_else(|| PathBuf::from("."))
            })
            .as_path(),
    )
}

#[cfg(not(windows))]
pub fn pack(_root: &Path) -> Result<Vec<u8>, String> {
    Err("embedded runtime packing is not available on this platform".into())
}

#[cfg(not(windows))]
pub fn extract(_archive: &[u8], _cache: &Path) -> Result<PathBuf, String> {
    Err("embedded runtime extraction is not available on this platform".into())
}

/// No embedded components to initialize when they are linked statically.
///
/// # Errors
/// Never fails on this platform.
#[cfg(not(windows))]
pub fn initialize(archive: &[u8]) -> Result<(), String> {
    if archive.is_empty() {
        return Ok(());
    }
    Err("embedded runtime extraction is not available on this platform".into())
}

/// Start initializing embedded components on a background thread.
///
/// # Errors
/// Returns an error when an archive is present because extraction is unavailable
/// on this platform. An empty archive is a no-op.
#[cfg(not(windows))]
pub fn start_background_initialize(archive: &'static [u8]) -> Result<(), String> {
    if archive.is_empty() {
        return Ok(());
    }
    Err("embedded runtime extraction is not available on this platform".into())
}

/// Wait for any background initialization to finish.
///
/// # Errors
/// Never fails on this platform.
#[cfg(not(windows))]
#[allow(
    clippy::unnecessary_wraps,
    reason = "Shared cross-platform API reports extraction errors on Windows"
)]
pub fn ensure_initialized() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn shutdown() {}

#[cfg(windows)]
mod windows {
    //! Required runtime files embedded in the GUI; user documents remain beside it.
    use crate::{hash, preparation::state};
    use serde::{Deserialize, Serialize};
    use std::{
        collections::HashSet,
        fs,
        io::{self, Read},
        os::windows::{
            fs::{MetadataExt, OpenOptionsExt},
            process::CommandExt,
        },
        path::{Component, Path, PathBuf},
        sync::{Mutex, PoisonError},
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };

    struct BackgroundInit {
        handle: Option<JoinHandle<Result<(), String>>>,
        result: Option<Result<(), String>>,
        shutting_down: bool,
    }

    impl BackgroundInit {
        const fn new() -> Self {
            Self {
                handle: None,
                result: None,
                shutting_down: false,
            }
        }

        fn start(
            &mut self,
            job: impl FnOnce() -> Result<(), String> + Send + 'static,
        ) -> Result<(), String> {
            if self.shutting_down {
                return Err("Runtime is shutting down".into());
            }
            if self.handle.is_some() || self.result.is_some() {
                return Err("Runtime initialization already started".into());
            }
            let handle = thread::Builder::new()
                .name("dvda-runtime".into())
                .spawn(job)
                .map_err(|error| format!("Cannot start runtime initialization: {error}"))?;
            self.handle = Some(handle);
            Ok(())
        }

        fn ensure(&mut self) -> Result<(), String> {
            if let Some(result) = &self.result {
                return result.clone();
            }
            let Some(handle) = self.handle.take() else {
                return Ok(());
            };
            let result = match handle.join() {
                Ok(result) => result,
                Err(_) => Err("Runtime initialization thread panicked".into()),
            };
            self.result = Some(result.clone());
            result
        }

        /// Permanently reject new workers and wait for any in-flight worker.
        fn begin_shutdown(&mut self) -> Result<(), String> {
            self.shutting_down = true;
            self.ensure()
        }
    }

    static INIT_LOCK: Mutex<()> = Mutex::new(());
    static LOCKED_FILES: Mutex<Vec<fs::File>> = Mutex::new(Vec::new());
    static OWNED_WORKSPACE: Mutex<Option<crate::workspace::Workspace>> = Mutex::new(None);
    static BACKGROUND: Mutex<BackgroundInit> = Mutex::new(BackgroundInit::new());
    pub use dvda_native::compression::ARCHIVE_MAGIC;
    const MAX_FILE: usize = 128 * 1024 * 1024;
    const REPARSE_POINT: u32 = 0x400;
    const CLEANUP_SCRIPT: &str = r"
function Remove-CleanupItem($item) {
    $attributes = $item.Attributes
    if (-not ($attributes -band [IO.FileAttributes]::ReparsePoint)) {
        if ($item.PSIsContainer) {
            foreach ($child in Get-ChildItem -LiteralPath $item.FullName -Force -ErrorAction Stop) {
                Remove-CleanupItem $child
            }
        }
        if ($attributes -band [IO.FileAttributes]::ReadOnly) {
            [IO.File]::SetAttributes($item.FullName, ($attributes -band (-bnot [IO.FileAttributes]::ReadOnly)))
        }
    }
    if ($item.PSIsContainer) {
        [IO.Directory]::Delete($item.FullName, $false)
    } else {
        [IO.File]::Delete($item.FullName)
    }
}

try {
    $parentProcess = Get-Process -Id ([int]$env:DVDA_CLEANUP_PID) -ErrorAction Stop
    # Hold the handle so the identity check and wait use the same process.
    $null = $parentProcess.Handle
    if ($parentProcess.StartTime.ToFileTimeUtc() -eq [int64]$env:DVDA_CLEANUP_START_TIME) {
        $parentProcess.WaitForExit()
    }
} catch {
    # The parent can exit before its handle is opened.
}
$expectedParent = [IO.Path]::GetFullPath($env:DVDA_CLEANUP_ROOT)
for ($i = 0; $i -lt 30; $i++) {
    try {
        $item = Get-Item -LiteralPath $env:DVDA_CLEANUP_DIR -Force -ErrorAction Stop
        if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            -not [string]::Equals($item.Parent.FullName, $expectedParent, [StringComparison]::OrdinalIgnoreCase)) {
            break
        }
        Remove-CleanupItem $item
        break
    } catch [System.Management.Automation.ItemNotFoundException] {
        break
    } catch {
        Start-Sleep -Milliseconds 200
    }
}
";
    #[derive(Serialize, Deserialize)]
    struct Entry {
        path: String,
        sha256: String,
        size: usize,
        offset: usize,
        length: usize,
    }

    pub fn directory() -> Option<&'static Path> {
        super::DIRECTORY.get().map(PathBuf::as_path)
    }
    fn relative(path: &str) -> Result<(PathBuf, String), String> {
        if path.is_empty()
            || path.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
            || path.bytes().any(|byte| byte < 32)
        {
            return Err("Invalid runtime path".into());
        }
        let mut parsed = PathBuf::new();
        let mut names = Vec::new();
        for component in Path::new(path).components() {
            let Component::Normal(part) = component else {
                return Err("Invalid runtime path".into());
            };
            let part = part.to_str().ok_or("Invalid runtime path")?;
            let lower = part.to_lowercase();
            let device = lower
                .split('.')
                .next()
                .unwrap_or_default()
                .trim_end_matches(' ');
            if part.ends_with(['.', ' '])
                || matches!(device, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
                || (device.starts_with("com") || device.starts_with("lpt"))
                    && matches!(
                        device.get(3..),
                        Some(
                            "0" | "1"
                                | "2"
                                | "3"
                                | "4"
                                | "5"
                                | "6"
                                | "7"
                                | "8"
                                | "9"
                                | "¹"
                                | "²"
                                | "³"
                        )
                    )
            {
                return Err("Invalid runtime path".into());
            }
            parsed.push(part);
            names.push(lower);
        }
        if names.is_empty() {
            return Err("Invalid runtime path".into());
        }
        Ok((parsed, names.join("/")))
    }
    /// # Errors
    /// Returns an error if directory traversal or file reads fail, a symlink is
    /// encountered, a file is empty or exceeds 128 MiB, or compression or metadata
    /// serialization fails.
    pub fn pack(root: &Path) -> Result<Vec<u8>, String> {
        fn collect(root: &Path, folder: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                if entry.file_type()?.is_symlink() {
                    return Err(io::Error::other("Runtime symlink is not supported"));
                }
                if entry.file_type()?.is_dir() {
                    collect(root, &entry.path(), files)?;
                } else {
                    files.push(entry.path().strip_prefix(root).unwrap().to_owned());
                }
            }
            Ok(())
        }
        let mut files = Vec::new();
        collect(root, root, &mut files).map_err(|e| e.to_string())?;
        files.sort();
        let mut entries = Vec::new();
        let mut payload = Vec::new();
        for path in files {
            let data = fs::read(root.join(&path)).map_err(|e| e.to_string())?;
            if data.is_empty() || data.len() > MAX_FILE {
                return Err(format!("Invalid runtime file size: {}", path.display()));
            }
            let compressed =
                dvda_native::compression::compress(&data).map_err(|e| e.to_string())?;
            entries.push(Entry {
                path: path.to_string_lossy().replace('\\', "/"),
                sha256: hash::hex_digest(&data),
                size: data.len(),
                offset: payload.len(),
                length: compressed.len(),
            });
            payload.extend(compressed);
        }
        let metadata = serde_json::to_vec(&entries).map_err(|e| e.to_string())?;
        let mut output = ARCHIVE_MAGIC.to_vec();
        // The wire header stores the low four length bytes, including for oversized input.
        output.extend_from_slice(&metadata.len().to_le_bytes()[..4]);
        output.extend(metadata);
        output.extend(payload);
        Ok(output)
    }

    fn safe_target(root: &Path, relative: &Path) -> Result<PathBuf, String> {
        // Reject directory junctions and symlinks, including existing leaf files.
        let target = root.join(relative);
        let ancestors: Vec<_> = target.ancestors().collect();
        for path in ancestors.into_iter().rev() {
            // A bare Windows drive or UNC prefix is not a directory.
            if path.as_os_str().is_empty()
                || matches!(path.components().next_back(), Some(Component::Prefix(_)))
            {
                continue;
            }
            match fs::symlink_metadata(path) {
                Ok(metadata) => check_reparse_point(&metadata)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(target)
    }

    fn check_reparse_point(metadata: &fs::Metadata) -> Result<(), String> {
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err("Runtime contains a reparse point".into());
        }
        Ok(())
    }

    fn canonical_inside(path: &Path, canonical_root: &Path) -> Result<PathBuf, String> {
        let canonical = fs::canonicalize(path).map_err(|e| e.to_string())?;
        if !canonical.starts_with(canonical_root) {
            return Err("Runtime path escapes the cache directory".into());
        }
        Ok(canonical)
    }

    fn verify_tree(root: &Path, names: &mut HashSet<String>) -> Result<(), String> {
        let mut directories = vec![root.to_owned()];
        while let Some(directory) = directories.pop() {
            for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let metadata = entry.metadata().map_err(|e| e.to_string())?;
                check_reparse_point(&metadata)?;
                let path = entry.path();
                if metadata.is_dir() {
                    directories.push(path);
                } else {
                    let path = path.strip_prefix(root).map_err(|e| e.to_string())?;
                    let path = path.to_str().ok_or("Invalid runtime path")?;
                    let (_, name) = relative(&path.replace('\\', "/"))?;
                    if !metadata.is_file() || !names.remove(&name) {
                        return Err(format!("Unexpected runtime file: {path}"));
                    }
                }
            }
        }
        if !names.is_empty() {
            return Err("Runtime cache is missing archive entries".into());
        }
        Ok(())
    }
    /// # Errors
    /// Returns an error for malformed headers, metadata, paths, duplicate entries,
    /// invalid sizes or payload ranges, reparse points, cache creation/locking or
    /// file-write failures, decompression failures, or checksum mismatches.
    ///
    /// # Panics
    /// The header conversion requires exactly four bytes; the checked `8..12`
    /// slice enforces that invariant before conversion.
    pub fn extract(archive: &[u8], cache: &Path) -> Result<PathBuf, String> {
        extract_locked(archive, cache).map(|(root, _locked, _has_dll)| root)
    }

    fn extract_locked(
        archive: &[u8],
        cache: &Path,
    ) -> Result<(PathBuf, Vec<fs::File>, bool), String> {
        if archive.get(..8) != Some(ARCHIVE_MAGIC.as_slice()) {
            return Err("Invalid runtime archive header".into());
        }
        let length = u32::from_le_bytes(
            archive
                .get(8..12)
                .ok_or("Truncated runtime archive")?
                .try_into()
                .unwrap(),
        ) as usize;
        let metadata = archive
            .get(12..12 + length)
            .ok_or("Truncated runtime metadata")?;
        let entries: Vec<Entry> = serde_json::from_slice(metadata).map_err(|e| e.to_string())?;
        if entries.is_empty() {
            return Err("Empty runtime archive".into());
        }
        let has_dll = entries.iter().any(|entry| {
            Path::new(&entry.path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
        });
        let payload = &archive[12 + length..];
        let digest = hash::hex_digest(archive);
        let cache = std::path::absolute(cache).map_err(|e| e.to_string())?;
        safe_target(&cache, Path::new(""))?;
        fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
        safe_target(&cache, Path::new(""))?;
        let lock = cache.join(format!("{digest}.lock"));
        let started = Instant::now();
        let _lock = loop {
            match fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .share_mode(0)
                .custom_flags(0x0020_0000) // FILE_FLAG_OPEN_REPARSE_POINT
                .open(&lock)
            {
                Ok(file) => {
                    check_reparse_point(&file.metadata().map_err(|e| e.to_string())?)?;
                    break file;
                }
                Err(error)
                    if error.raw_os_error() == Some(32)
                        && started.elapsed() < Duration::from_secs(120) =>
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(error) => return Err(format!("Cannot lock runtime cache: {error}")),
            }
        };
        let root = safe_target(&cache, Path::new(&digest))?;
        let locked_files = extract_entries(entries, payload, &root)?;
        Ok((root, locked_files, has_dll))
    }

    fn extract_entries(
        entries: Vec<Entry>,
        payload: &[u8],
        root: &Path,
    ) -> Result<Vec<fs::File>, String> {
        let mut names = HashSet::new();
        let paths = entries
            .iter()
            .map(|entry| {
                let (path, name) = relative(&entry.path)?;
                if !names.insert(name) || entry.size == 0 || entry.size > MAX_FILE {
                    return Err("Invalid runtime archive entry".to_owned());
                }
                Ok(path)
            })
            .collect::<Result<Vec<_>, String>>()?;
        fs::create_dir_all(root).map_err(|e| e.to_string())?;
        safe_target(root, Path::new(""))?;
        let canonical_root = fs::canonicalize(root).map_err(|e| e.to_string())?;
        let mut targets = HashSet::new();
        let mut locked_files = Vec::with_capacity(entries.len());
        for (entry, path) in entries.into_iter().zip(paths) {
            let target = safe_target(root, &path)?;
            let parent = target.parent().ok_or("Runtime target has no parent")?;
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            let target = safe_target(root, &path)?;
            canonical_inside(parent, &canonical_root)?;
            let existing = match fs::symlink_metadata(&target) {
                Ok(metadata) => {
                    check_reparse_point(&metadata)?;
                    if !metadata.is_file()
                        || !targets.insert(canonical_inside(&target, &canonical_root)?)
                    {
                        return Err("Invalid runtime target".into());
                    }
                    Some(metadata)
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.to_string()),
            };
            let end = entry
                .offset
                .checked_add(entry.length)
                .ok_or("Runtime offset overflow")?;
            let compressed = payload
                .get(entry.offset..end)
                .ok_or("Truncated runtime payload")?;
            let file = extract_entry(&entry, compressed, &target, existing.as_ref())?;
            if existing.is_none() && !targets.insert(canonical_inside(&target, &canonical_root)?) {
                return Err("Invalid runtime target".into());
            }
            locked_files.push(file);
        }
        safe_target(root, Path::new(""))?;
        verify_tree(root, &mut names)?;
        Ok(locked_files)
    }

    fn extract_entry(
        entry: &Entry,
        compressed: &[u8],
        target: &Path,
        existing: Option<&fs::Metadata>,
    ) -> Result<fs::File, String> {
        if existing.is_some()
            && let Some((file, permissions)) = open_locked_entry(target, entry)?
        {
            if !permissions.readonly() {
                set_readonly(target, permissions, true).map_err(|e| e.to_string())?;
            }
            return Ok(file);
        }
        let data = dvda_native::compression::decompress(compressed, entry.size)
            .map_err(|e| e.to_string())?;
        if hash::hex_digest(&data) != entry.sha256 {
            return Err(format!("Runtime checksum mismatch: {}", entry.path));
        }
        if let Some(metadata) = existing {
            set_readonly(target, metadata.permissions(), false).map_err(|e| e.to_string())?;
        }
        if let Err(error) = state::write_bytes(target, &data) {
            if let Some(metadata) = existing {
                let _ = fs::set_permissions(target, metadata.permissions());
            }
            return Err(format!(
                "Cannot write runtime file {}: {}",
                target.display(),
                error.message
            ));
        }
        let (file, permissions) = open_locked_entry_matching(target, &data)?
            .ok_or_else(|| format!("Runtime checksum mismatch: {}", entry.path))?;
        if !permissions.readonly() {
            set_readonly(target, permissions, true).map_err(|e| e.to_string())?;
        }
        Ok(file)
    }

    fn open_locked_handle(
        target: &Path,
        expected_size: usize,
    ) -> Result<Option<(fs::File, fs::Permissions)>, String> {
        let file = fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ (deny write/delete while loaded)
            .custom_flags(0x0020_0000) // FILE_FLAG_OPEN_REPARSE_POINT
            .open(target)
            .map_err(|e| format!("Cannot lock runtime file {}: {e}", target.display()))?;
        let metadata = file.metadata().map_err(|e| e.to_string())?;
        check_reparse_point(&metadata)?;
        if !metadata.is_file() {
            return Err("Invalid runtime target".into());
        }
        if metadata.len() != expected_size as u64 {
            return Ok(None);
        }
        Ok(Some((file, metadata.permissions())))
    }

    fn open_locked_entry(
        target: &Path,
        entry: &Entry,
    ) -> Result<Option<(fs::File, fs::Permissions)>, String> {
        let Some((file, permissions)) = open_locked_handle(target, entry.size)? else {
            return Ok(None);
        };
        if hash::reader_digest(&file).map_err(|e| e.to_string())? != entry.sha256 {
            return Ok(None);
        }
        Ok(Some((file, permissions)))
    }

    fn file_matches_bytes(file: &mut fs::File, expected: &[u8]) -> io::Result<bool> {
        let mut buffer = vec![0u8; 64 * 1024];
        let mut offset = 0usize;
        loop {
            let count = match file.read(&mut buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if count == 0 {
                return Ok(offset == expected.len());
            }
            let Some(end) = offset.checked_add(count) else {
                return Ok(false);
            };
            if expected.get(offset..end) != Some(&buffer[..count]) {
                return Ok(false);
            }
            offset = end;
        }
    }

    fn open_locked_entry_matching(
        target: &Path,
        expected: &[u8],
    ) -> Result<Option<(fs::File, fs::Permissions)>, String> {
        let Some((mut file, permissions)) = open_locked_handle(target, expected.len())? else {
            return Ok(None);
        };
        if !file_matches_bytes(&mut file, expected).map_err(|e| e.to_string())? {
            return Ok(None);
        }
        Ok(Some((file, permissions)))
    }

    fn set_readonly(
        path: &Path,
        mut permissions: fs::Permissions,
        readonly: bool,
    ) -> io::Result<()> {
        if permissions.readonly() != readonly {
            permissions.set_readonly(readonly);
            fs::set_permissions(path, permissions)?;
        }
        Ok(())
    }

    fn configure_default_dll_directories() -> Result<(), String> {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetDefaultDllDirectories(flags: u32) -> i32;
        }
        // Restrict DLL search before Slint or workers start: only System32 and
        // explicitly added runtime directories, never the current directory or PATH.
        // SAFETY: 0x400 | 0x800 are valid loader search flags and no pointers are passed.
        unsafe {
            if SetDefaultDllDirectories(0x400 | 0x800) == 0 {
                return Err(format!(
                    "Cannot restrict DLL search: {}",
                    io::Error::last_os_error()
                ));
            }
        }
        Ok(())
    }

    fn add_runtime_dll_directory(root: &Path) -> Result<(), String> {
        use std::{ffi::c_void, os::windows::ffi::OsStrExt};
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AddDllDirectory(path: *const u16) -> *mut c_void;
        }
        let path: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
        if path[..path.len() - 1].contains(&0) {
            return Err("Runtime directory contains a null character".to_owned());
        }
        // Keep the verified runtime directory registered for the process lifetime.
        // SAFETY: the UTF-16 path is NUL-terminated and live for the call.
        unsafe {
            if AddDllDirectory(path.as_ptr()).is_null() {
                return Err(format!(
                    "Cannot register runtime DLL directory: {}",
                    io::Error::last_os_error()
                ));
            }
        }
        Ok(())
    }

    fn configure_library_search(root: &Path) -> Result<(), String> {
        configure_default_dll_directories()?;
        add_runtime_dll_directory(root)
    }

    fn current_process_start_time() -> Result<u64, String> {
        use std::ffi::c_void;

        #[derive(Default)]
        #[repr(C)]
        struct FileTime {
            low: u32,
            high: u32,
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn GetProcessTimes(
                process: *mut c_void,
                creation: *mut FileTime,
                exit: *mut FileTime,
                kernel: *mut FileTime,
                user: *mut FileTime,
            ) -> i32;
        }

        let mut creation = FileTime::default();
        let mut exit = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        // SAFETY: the current-process pseudo-handle is valid and each output is
        // a separate, writable FILETIME with the C layout.
        if unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &raw mut creation,
                &raw mut exit,
                &raw mut kernel,
                &raw mut user,
            )
        } == 0
        {
            return Err(format!(
                "Cannot get runtime process creation time: {}",
                io::Error::last_os_error()
            ));
        }
        Ok((u64::from(creation.high) << 32) | u64::from(creation.low))
    }

    /// Initialize embedded components.
    ///
    /// # Errors
    /// Returns an error if workspace creation or archive extraction fails,
    /// the process creation time or `SystemRoot` is unavailable, the cleanup process
    /// cannot start, DLL search configuration fails, or a nonempty runtime has
    /// already been initialized.
    /// An empty archive is a no-op.
    pub fn initialize(archive: &[u8]) -> Result<(), String> {
        if archive.is_empty() {
            return Ok(());
        }
        let _guard = INIT_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        if super::DIRECTORY.get().is_some() {
            return Err("Runtime already initialized".into());
        }
        let workspace = crate::workspace::Workspace::create(Path::new(""), false)?;
        let cache = workspace.path().join("runtime");
        let (root, locked, has_dll) = extract_locked(archive, &cache)?;
        if has_dll {
            // Loaded Windows DLLs cannot be removed before the owning process exits.
            // The helper owns only this uniquely allocated directory, never a shared cache.
            let workspace_parent = workspace
                .path()
                .parent()
                .ok_or("Runtime workspace has no parent")?;
            let powershell = std::env::var_os("SystemRoot")
                .map(PathBuf::from)
                .ok_or("SystemRoot is unavailable; cannot locate Windows PowerShell")?
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            std::process::Command::new(powershell)
                .args(["-NoProfile", "-NonInteractive", "-Command", CLEANUP_SCRIPT])
                .env("DVDA_CLEANUP_DIR", workspace.path())
                .env("DVDA_CLEANUP_PID", std::process::id().to_string())
                .env(
                    "DVDA_CLEANUP_START_TIME",
                    current_process_start_time()?.to_string(),
                )
                .env("DVDA_CLEANUP_ROOT", workspace_parent)
                .creation_flags(0x0800_0000)
                .spawn()
                .map_err(|e| format!("Cannot start runtime cleanup: {e}"))?;
            configure_library_search(&root)?;
            // Keep the exclusive lease until process teardown; the helper then removes it.
            std::mem::forget(workspace);
        } else {
            configure_library_search(&root)?;
            *OWNED_WORKSPACE
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(workspace);
        }
        *LOCKED_FILES.lock().unwrap_or_else(PoisonError::into_inner) = locked;
        super::DIRECTORY
            .set(root)
            .map_err(|_| "Runtime already initialized".to_owned())
    }

    /// Start extracting embedded components on a background thread.
    ///
    /// An empty archive is a no-op and spawns no thread.
    ///
    /// # Errors
    /// Returns an error if DLL search hardening or thread creation fails, or if
    /// runtime initialization was already started.
    pub fn start_background_initialize(archive: &'static [u8]) -> Result<(), String> {
        if archive.is_empty() {
            return Ok(());
        }
        configure_default_dll_directories()?;
        if super::DIRECTORY.get().is_some() {
            return Err("Runtime already initialized".into());
        }
        BACKGROUND
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .start(move || initialize(archive))
    }

    /// Wait for background runtime extraction and cache its result.
    ///
    /// # Errors
    /// Returns the extraction error reported by the background initializer.
    pub fn ensure_initialized() -> Result<(), String> {
        BACKGROUND
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ensure()
    }

    fn clear_readonly_tree(root: &Path) {
        let mut stack = vec![root.to_owned()];
        while let Some(path) = stack.pop() {
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.file_attributes() & REPARSE_POINT != 0 {
                continue;
            }
            if metadata.is_dir()
                && let Ok(entries) = fs::read_dir(&path)
            {
                for entry in entries.flatten() {
                    stack.push(entry.path());
                }
            }
            if metadata.permissions().readonly() {
                let _ = set_readonly(&path, metadata.permissions(), false);
            }
        }
    }

    pub fn shutdown() {
        // Mark shutdown and join any in-flight background initializer before
        // releasing its files and workspace; otherwise extraction could finish
        // after cleanup or a new worker could still spawn. The background worker
        // only touches INIT_LOCK, so holding BACKGROUND while joining is safe.
        let _ = BACKGROUND
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .begin_shutdown();
        let _guard = INIT_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        LOCKED_FILES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let workspace = OWNED_WORKSPACE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(workspace) = workspace {
            clear_readonly_tree(workspace.path());
            drop(workspace);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::{Arc, mpsc};

        #[test]
        fn background_initialization_waits_and_caches_result() {
            let slot = Arc::new(Mutex::new(BackgroundInit::new()));
            let (started_tx, started_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let thread_runs = Arc::clone(&runs);
            slot.lock()
                .unwrap()
                .start(move || {
                    thread_runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    Err("expected extraction failure".into())
                })
                .unwrap();
            started_rx.recv().unwrap();
            let (result_tx, result_rx) = mpsc::channel();
            let ensurer = {
                let slot = Arc::clone(&slot);
                thread::spawn(move || {
                    let result = slot.lock().unwrap().ensure();
                    result_tx.send(result).unwrap();
                })
            };
            assert!(result_rx.recv_timeout(Duration::from_millis(100)).is_err());
            release_tx.send(()).unwrap();
            assert_eq!(
                result_rx
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap()
                    .unwrap_err(),
                "expected extraction failure"
            );
            ensurer.join().unwrap();
            assert_eq!(
                slot.lock().unwrap().ensure().unwrap_err(),
                "expected extraction failure"
            );
            assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 1);
        }

        #[test]
        fn shutdown_rejects_background_start_and_joins_in_flight_worker() {
            let mut idle = BackgroundInit::new();
            assert_eq!(idle.begin_shutdown(), Ok(()));
            assert_eq!(
                idle.start(|| Ok(())).unwrap_err(),
                "Runtime is shutting down"
            );

            let slot = Arc::new(Mutex::new(BackgroundInit::new()));
            let (started_tx, started_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let thread_runs = Arc::clone(&runs);
            slot.lock()
                .unwrap()
                .start(move || {
                    thread_runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    Ok(())
                })
                .unwrap();
            started_rx.recv().unwrap();
            assert_eq!(
                slot.lock().unwrap().start(|| Ok(())).unwrap_err(),
                "Runtime initialization already started"
            );
            let (shutdown_tx, shutdown_rx) = mpsc::channel();
            let shutdown = {
                let slot = Arc::clone(&slot);
                thread::spawn(move || {
                    let result = slot.lock().unwrap().begin_shutdown();
                    shutdown_tx.send(result).unwrap();
                })
            };
            assert!(
                shutdown_rx
                    .recv_timeout(Duration::from_millis(100))
                    .is_err()
            );
            release_tx.send(()).unwrap();
            assert_eq!(
                shutdown_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
                Ok(())
            );
            shutdown.join().unwrap();
            assert_eq!(
                slot.lock().unwrap().start(|| Ok(())).unwrap_err(),
                "Runtime is shutting down"
            );
            assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 1);
        }

        /// Only this test may touch the process-global runtime lifecycle statics
        /// (`BACKGROUND` and `DIRECTORY`), because they are one-shot per process.
        #[test]
        fn runtime_lifecycle_awaits_extraction_resolves_paths_and_shuts_down() {
            let root = std::env::temp_dir().join(format!(
                "dvda-runtime-lifecycle-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let input = root.join("input");
            fs::create_dir_all(input.join("data/menu")).unwrap();
            fs::write(input.join("data/menu/activeheader"), b"header").unwrap();
            let archive: &'static [u8] = Box::leak(pack(&input).unwrap().into_boxed_slice());

            crate::runtime::start_background_initialize(&[]).unwrap();
            assert_eq!(crate::runtime::ensure_initialized(), Ok(()));

            let source = root.join("source");
            fs::create_dir_all(&source).unwrap();
            let profile = root.join("profile.json");
            fs::write(
                &profile,
                serde_json::json!({
                    "Version": 1,
                    "Language": "en",
                    "Values": {
                        "DVDA_SRC": source,
                        "DVDA_BUILD_DIR": root.join("build"),
                        "DVDA_MENU": "on",
                    }
                })
                .to_string(),
            )
            .unwrap();
            let options = crate::app::AppOptions::load(Some(&profile)).unwrap();
            assert_eq!(options.text("MenuRuntimeDirectory"), "");

            let guard = INIT_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
            crate::runtime::start_background_initialize(archive).unwrap();
            assert_eq!(
                crate::runtime::start_background_initialize(archive).unwrap_err(),
                "Runtime initialization already started"
            );
            let (result_tx, result_rx) = mpsc::channel();
            let ensurer = thread::spawn(move || {
                let result = crate::runtime::ensure_initialized();
                result_tx.send(result).unwrap();
            });
            assert!(result_rx.recv_timeout(Duration::from_millis(100)).is_err());
            drop(guard);
            assert_eq!(
                result_rx.recv_timeout(Duration::from_secs(10)).unwrap(),
                Ok(())
            );
            ensurer.join().unwrap();

            let runtime_root = crate::runtime::directory().expect("runtime directory");
            assert!(runtime_root.join("data/menu/activeheader").is_file());
            let job = options.build_job(true).unwrap();
            assert_eq!(job.author_source, runtime_root.join("data"));
            assert_eq!(job.menu_binary_directory, runtime_root);

            crate::runtime::shutdown();
            assert!(!runtime_root.exists());
            let workspace = runtime_root.parent().unwrap().parent().unwrap();
            assert!(!workspace.exists());
            assert!(LOCKED_FILES.lock().unwrap().is_empty());
            assert!(OWNED_WORKSPACE.lock().unwrap().is_none());
            assert!(crate::runtime::start_background_initialize(archive).is_err());
            fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn archive_reuses_repairs_and_serializes_concurrent_startup() {
            let root = std::env::temp_dir().join(format!(
                "dvda-runtime-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let input = root.join("input");
            fs::create_dir_all(input.join("data")).unwrap();
            let data = vec![42u8; 32768];
            fs::write(input.join("codec.dll"), &data).unwrap();
            fs::write(input.join("data/config.xml"), b"config").unwrap();
            let archive = pack(&input).unwrap();
            let cache = root.join("cache");
            let output = extract(&archive, &cache).unwrap();
            let time = fs::metadata(output.join("codec.dll"))
                .unwrap()
                .modified()
                .unwrap();
            assert_eq!(extract(&archive, &cache).unwrap(), output);
            assert_eq!(
                fs::metadata(output.join("codec.dll"))
                    .unwrap()
                    .modified()
                    .unwrap(),
                time
            );
            let codec = output.join("codec.dll");
            let permissions = fs::metadata(&codec).unwrap().permissions();
            assert!(permissions.readonly());
            // Clearing readonly without changing bytes must still reuse the file and restore readonly.
            set_readonly(&codec, permissions, false).unwrap();
            assert!(!fs::metadata(&codec).unwrap().permissions().readonly());
            assert_eq!(extract(&archive, &cache).unwrap(), output);
            assert!(fs::metadata(&codec).unwrap().permissions().readonly());
            assert_eq!(fs::metadata(&codec).unwrap().modified().unwrap(), time);
            let permissions = fs::metadata(&codec).unwrap().permissions();
            set_readonly(&codec, permissions, false).unwrap();
            fs::write(&codec, vec![43; data.len()]).unwrap();
            assert!(open_locked_entry_matching(&codec, &data).unwrap().is_none());
            fs::OpenOptions::new()
                .write(true)
                .open(output.join("codec.dll"))
                .unwrap()
                .set_modified(time)
                .unwrap();
            set_readonly(&codec, fs::metadata(&codec).unwrap().permissions(), true).unwrap();
            std::thread::scope(|scope| {
                for _ in 0..3 {
                    scope.spawn(|| extract(&archive, &cache).unwrap());
                }
            });
            assert_eq!(fs::read(output.join("codec.dll")).unwrap(), data);
            assert!(extract(&archive[..archive.len() - 1], &cache).is_err());
            for path in [
                "../evil",
                "C:/evil",
                "/evil",
                "data/../../evil",
                "data\\evil",
            ] {
                assert!(relative(path).is_err());
            }
            for path in [codec, output.join("data/config.xml")] {
                set_readonly(&path, fs::metadata(&path).unwrap().permissions(), false).unwrap();
            }
            fs::remove_dir_all(root).unwrap();
        }
    }
}

#[cfg(windows)]
pub use windows::{
    ARCHIVE_MAGIC, directory, ensure_initialized, extract, initialize, pack, shutdown,
    start_background_initialize,
};
