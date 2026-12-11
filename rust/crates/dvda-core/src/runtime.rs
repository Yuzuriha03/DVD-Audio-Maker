//! Required runtime files embedded in the GUI; on Android the native
//! components are linked statically, so packing and extraction are unavailable.
#[cfg(not(windows))]
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[cfg(not(windows))]
pub fn directory() -> Option<&'static Path> {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    Some(
        DIR.get_or_init(|| {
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
///
/// # Safety
/// Call once from main before any other thread or native component is started.
#[cfg(not(windows))]
pub unsafe fn initialize(archive: &[u8]) -> Result<(), String> {
    if archive.is_empty() {
        return Ok(());
    }
    Err("embedded runtime extraction is not available on this platform".into())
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
        fs, io,
        os::windows::{
            fs::{MetadataExt, OpenOptionsExt},
            process::CommandExt,
        },
        path::{Component, Path, PathBuf},
        sync::{Mutex, OnceLock, PoisonError},
        time::{Duration, Instant},
    };

    static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
    static LOCKED_FILES: Mutex<Vec<fs::File>> = Mutex::new(Vec::new());
    static OWNED_WORKSPACE: Mutex<Option<crate::workspace::Workspace>> = Mutex::new(None);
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
        DIRECTORY.get().map(PathBuf::as_path)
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
        let mut freshly_written = false;
        if existing.is_none() || open_locked_entry(target, entry, true)?.is_none() {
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
            freshly_written = true;
        }
        let metadata = fs::symlink_metadata(target).map_err(|e| e.to_string())?;
        check_reparse_point(&metadata)?;
        set_readonly(target, metadata.permissions(), true).map_err(|e| e.to_string())?;
        open_locked_entry(target, entry, !freshly_written)?
            .ok_or_else(|| format!("Runtime checksum mismatch: {}", entry.path))
    }

    fn open_locked_entry(
        target: &Path,
        entry: &Entry,
        verify_hash: bool,
    ) -> Result<Option<fs::File>, String> {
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
        if metadata.len() != entry.size as u64
            || (verify_hash
                && hash::reader_digest(&file).map_err(|e| e.to_string())? != entry.sha256)
        {
            return Ok(None);
        }
        Ok(Some(file))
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

    fn configure_library_search(root: &Path) -> Result<(), String> {
        use std::{ffi::c_void, os::windows::ffi::OsStrExt};
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetDefaultDllDirectories(flags: u32) -> i32;
            fn AddDllDirectory(path: *const u16) -> *mut c_void;
        }
        let path: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
        if path[..path.len() - 1].contains(&0) {
            return Err("Runtime directory contains a null character".to_owned());
        }
        // Keep the verified runtime directory registered for the process lifetime.
        // Search only this directory and System32, not the current directory or PATH.
        // SAFETY: the flags are valid and the UTF-16 path is NUL-terminated and live.
        unsafe {
            if SetDefaultDllDirectories(0x400 | 0x800) == 0 {
                return Err(format!(
                    "Cannot restrict DLL search: {}",
                    io::Error::last_os_error()
                ));
            }
            if AddDllDirectory(path.as_ptr()).is_null() {
                return Err(format!(
                    "Cannot register runtime DLL directory: {}",
                    io::Error::last_os_error()
                ));
            }
        }
        Ok(())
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
    ///
    /// # Safety
    /// Call once from main before any other thread or native component is started.
    pub unsafe fn initialize(archive: &[u8]) -> Result<(), String> {
        if archive.is_empty() {
            return Ok(());
        }
        if DIRECTORY.get().is_some() {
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
            // Keep the exclusive lease until process teardown; the helper then removes it.
            std::mem::forget(workspace);
        } else {
            *OWNED_WORKSPACE
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(workspace);
        }
        *LOCKED_FILES.lock().unwrap_or_else(PoisonError::into_inner) = locked;
        configure_library_search(&root)?;
        // SAFETY: this startup-only call precedes all threads and native library loading.
        unsafe {
            std::env::set_var("DVDA_MENU_NATIVE_DIR", &root);
        }
        DIRECTORY
            .set(root)
            .map_err(|_| "Runtime already initialized".to_owned())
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
            set_readonly(&codec, permissions, false).unwrap();
            fs::write(&codec, vec![43; data.len()]).unwrap();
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
pub use windows::{ARCHIVE_MAGIC, directory, extract, initialize, pack, shutdown};
