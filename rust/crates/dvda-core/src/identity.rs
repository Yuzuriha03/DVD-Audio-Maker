//! Bounded file fingerprints compatible with the existing preparation cache.
use crate::platform::{MetadataExt, OpenOptionsExt};
use serde_json::{Value, json};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
};

const SAMPLE_BYTES: usize = 64 * 1024;
const FILETIME_EPOCH_TICKS: u64 = 504_911_232_000_000_000;

#[cfg(target_os = "android")]
pub(crate) fn duplicate_source_fd(path: &str) -> Option<io::Result<File>> {
    use std::os::fd::FromRawFd;

    let fd = path.strip_prefix("/proc/self/fd/")?.parse::<i32>().ok()?;
    // SAFETY: fcntl(F_DUPFD_CLOEXEC) accepts any integer fd and fails cleanly for invalid ones.
    let duplicated = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 0) };
    Some(if duplicated < 0 {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: fcntl returned a new, owned CLOEXEC descriptor, transferred to File once.
        Ok(unsafe { File::from_raw_fd(duplicated) })
    })
}

/// Opens a file for image decoding, duplicating Android SAF `/proc/self/fd/*`
/// descriptors instead of re-opening the procfs link.
pub(crate) fn open_image_file(path: &std::path::Path) -> io::Result<File> {
    #[cfg(target_os = "android")]
    if let Some(file) = path.to_str().and_then(duplicate_source_fd) {
        return file;
    }
    File::open(path)
}

/// Opens a file for reading while allowing only concurrent readers.
///
/// # Errors
/// Returns the OS error if opening the file fails, including sharing conflicts.
pub fn open_read(path: &str) -> io::Result<File> {
    #[cfg(target_os = "android")]
    if let Some(file) = duplicate_source_fd(path) {
        let mut file = file?;
        file.rewind()?;
        return Ok(file);
    }
    // Match File.OpenRead: concurrent readers are allowed, writers/deletion are not.
    OpenOptions::new().read(true).share_mode(1).open(path)
}

/// Computes size, timestamp, and bounded head/tail hashes for a regular file.
///
/// # Errors
/// Returns an error if metadata lookup, opening, seeking, or reading fails,
/// the path is not a regular file, or its timestamp exceeds the supported range.
pub fn compute(path: &str) -> io::Result<Value> {
    #[cfg(target_os = "android")]
    let (mut file, is_shared_fd) = if let Some(file) = duplicate_source_fd(path) {
        (file?, true)
    } else {
        (open_read(path)?, false)
    };
    #[cfg(not(target_os = "android"))]
    let (mut file, is_shared_fd) = (open_read(path)?, false);

    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Not a regular file",
        ));
    }
    let size = metadata.file_size();
    let ticks = metadata
        .last_write_time()
        .checked_add(FILETIME_EPOCH_TICKS)
        .filter(|value| i64::try_from(*value).is_ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "File timestamp overflow"))?;
    let mut head = vec![0; SAMPLE_BYTES.min(usize::try_from(size).unwrap_or(usize::MAX))];
    let mut tail = vec![0; head.len()];
    let tail_offset = size.saturating_sub(tail.len() as u64);
    if tail_offset == 0 {
        #[cfg(target_os = "android")]
        if is_shared_fd {
            use std::os::unix::fs::FileExt;

            file.read_exact_at(&mut head, 0)?;
        } else {
            file.read_exact(&mut head)?;
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = is_shared_fd;
            file.read_exact(&mut head)?;
        }
    } else {
        #[cfg(target_os = "android")]
        if is_shared_fd {
            use std::os::unix::fs::FileExt;

            file.read_exact_at(&mut head, 0)?;
            file.read_exact_at(&mut tail, tail_offset)?;
        } else {
            file.read_exact(&mut head)?;
            file.seek(SeekFrom::Start(tail_offset))?;
            file.read_exact(&mut tail)?;
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = is_shared_fd;
            file.read_exact(&mut head)?;
            file.seek(SeekFrom::Start(tail_offset))?;
            file.read_exact(&mut tail)?;
        }
    }
    let head_hash = crate::hash::hex_digest(&head);
    let tail_hash = if tail_offset == 0 {
        None
    } else {
        Some(crate::hash::hex_digest(&tail))
    };
    let tail_hash = tail_hash.as_deref().unwrap_or(head_hash.as_str());
    Ok(
        json!({"Path": path, "Size": size, "LastWriteUtcTicks": ticks,
        "HeadHash": &head_hash[..32],
        "TailHash": &tail_hash[..32]}),
    )
}

pub(crate) fn equivalent(left: &Value, right: &Value) -> bool {
    ["Size", "LastWriteUtcTicks", "HeadHash", "TailHash"]
        .iter()
        .all(|key| left.get(*key) == right.get(*key))
}

/// Returns a file identity, or JSON null when the identity cannot be computed.
///
/// # Errors
/// Returns an error if the request is not a string containing a file path.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatch preserves the owned-request API used by crate::dispatch"
)]
pub fn dispatch(request: Value) -> Result<Value, String> {
    let path = request.as_str().ok_or("Expected identity file path")?;
    Ok(compute(path).unwrap_or(Value::Null))
}
