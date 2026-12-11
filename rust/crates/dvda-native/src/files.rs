//! File operations used by publication. Moves never replace unless requested.
#[cfg(windows)]
use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
use std::{
    fs::{self, File, OpenOptions},
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
mod ordinal_case;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
    fn CopyFileW(source: *const u16, destination: *const u16, fail_if_exists: i32) -> i32;
    fn GetFileAttributesW(path: *const u16) -> u32;
    fn SetFileAttributesW(path: *const u16, attributes: u32) -> i32;
}

#[cfg(windows)]
fn wide(value: &OsStr) -> io::Result<Vec<u16>> {
    let mut result: Vec<_> = value.encode_wide().collect();
    if result.contains(&0) {
        return Err(io::Error::from_raw_os_error(123));
    }
    result.push(0);
    Ok(result)
}

/// Replace a staged publication file on the same volume, with write-through on Windows.
///
/// # Errors
/// Returns the OS error when replacing the destination fails.
pub fn replace_published_file(source: &Path, destination: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        move_with_flags(source, destination, 1 | 8)
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(source, destination)
    }
}

#[cfg(windows)]
fn move_with_flags(source: &Path, destination: &Path, flags: u32) -> io::Result<()> {
    let source = wide(source.as_os_str())?;
    let destination = wide(destination.as_os_str())?;
    // SAFETY: both NUL-terminated buffers remain valid for the synchronous call.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), flags) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Copy a file with optional replacement of an existing destination.
///
/// # Errors
/// Rejects paths containing NUL and returns the Windows error when copying fails or replacement is disallowed.
#[cfg(windows)]
pub fn copy_file(source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
    let source = wide(source.as_os_str())?;
    let destination = wide(destination.as_os_str())?;
    // SAFETY: both NUL-terminated buffers remain valid for the synchronous call.
    if unsafe { CopyFileW(source.as_ptr(), destination.as_ptr(), i32::from(!replace)) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Move a file with optional replacement and cross-volume support.
///
/// # Errors
/// Returns the OS error when the move fails or replacement is disallowed. If
/// source removal fails after publication, the destination remains in place.
pub fn move_file(source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
    #[cfg(windows)]
    let result = move_with_flags(source, destination, u32::from(replace));
    #[cfg(not(windows))]
    let result = if replace {
        fs::rename(source, destination)
    } else {
        link_or_copy_new(source, destination).and_then(|()| fs::remove_file(source))
    };
    match result {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            publish_cross_device_copy(source, destination, replace)?;
            fs::remove_file(source)
        }
        Err(error) => Err(error),
    }
}

fn publish_cross_device_copy(source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
    static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);
    let (stage, file) = loop {
        let sequence = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
        let name = format!(".dvda-move-{}-{sequence}.tmp", std::process::id());
        if destination
            .file_name()
            .is_some_and(|destination_name| destination_name.eq_ignore_ascii_case(&name))
        {
            continue;
        }
        let stage = destination.with_file_name(name);
        match create_new(&stage) {
            Ok(file) => break (stage, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    };
    #[cfg(windows)]
    let result = {
        drop(file);
        copy_file(source, &stage, true)
            .and_then(|()| move_with_flags(&stage, destination, u32::from(replace)))
    };
    #[cfg(not(windows))]
    let result = copy_into(source, file).and_then(|()| {
        if replace {
            fs::rename(&stage, destination)
        } else {
            link_or_copy_new(&stage, destination)?;
            fs::remove_file(&stage)
        }
    });
    if result.is_err() {
        #[cfg(windows)]
        if let Ok(path) = wide(stage.as_os_str()) {
            const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;
            const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
            // SAFETY: the NUL-terminated path remains valid for the synchronous call.
            let attributes = unsafe { GetFileAttributesW(path.as_ptr()) };
            if attributes != INVALID_FILE_ATTRIBUTES && attributes & FILE_ATTRIBUTE_READONLY != 0 {
                // SAFETY: the NUL-terminated path remains valid for the synchronous call.
                let _ = unsafe {
                    SetFileAttributesW(path.as_ptr(), attributes & !FILE_ATTRIBUTE_READONLY)
                };
            }
        }
        let _ = fs::remove_file(&stage);
    }
    result
}

#[cfg(not(windows))]
fn link_or_copy_new(source: &Path, destination: &Path) -> io::Result<()> {
    match fs::hard_link(source, destination) {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::Unsupported | io::ErrorKind::PermissionDenied
            ) =>
        {
            let file = create_new(destination)?;
            if let Err(copy_err) = copy_into(source, file) {
                let _ = fs::remove_file(destination);
                return Err(copy_err);
            }
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn create_new(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(not(windows))]
fn copy_into(source: &Path, mut destination: File) -> io::Result<()> {
    let mut source = File::open(source)?;
    let metadata = source.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Copy source must be a regular file",
        ));
    }
    io::copy(&mut source, &mut destination)?;
    destination.set_permissions(metadata.permissions())
}

#[cfg(not(windows))]
/// Copy a file, optionally replacing an existing destination.
///
/// # Errors
/// Returns the OS error when copying fails or replacement is disallowed.
pub fn copy_file(source: &Path, destination: &Path, replace: bool) -> io::Result<()> {
    if replace {
        return fs::copy(source, destination).map(|_| ());
    }
    let result = copy_into(source, create_new(destination)?);
    if result.is_err() {
        let _ = fs::remove_file(destination);
    }
    result
}

#[must_use]
pub fn ordinal_ignore_case(left: &str, right: &str) -> bool {
    ordinal_ignore_case_cmp(left, right).is_eq()
}

/// Match the frozen .NET ordinal baseline, including supplementary letters and
/// BMP symbol variants, without linguistic expansions or Unicode normalization.
pub fn ordinal_ignore_case_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    // .NET's ordinal ignore-case comparer orders valid supplementary scalars
    // after BMP characters. Raw UTF-16 unit order would incorrectly sort them
    // before U+E000..U+FFFF.
    left.chars()
        .map(ordinal_case::uppercase)
        .cmp(right.chars().map(ordinal_case::uppercase))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::unicode_not_nfc,
        reason = "The fixture intentionally tests non-NFC Unicode scalar mappings"
    )]
    fn ordinal_supplementary_case_matches_dotnet_without_expanding_sharp_s() {
        // Frozen against .NET 10 StringComparer.OrdinalIgnoreCase. Each row
        // covers a separate supplementary-plane alphabet with casing.
        for (upper, lower) in [
            ('\u{10400}', '\u{10428}'), // Deseret
            ('\u{104b0}', '\u{104d8}'), // Osage
            ('\u{10c80}', '\u{10cc0}'), // Old Hungarian
            ('\u{118a0}', '\u{118c0}'), // Warang Citi
            ('\u{16e40}', '\u{16e60}'), // Medefaidrin
            ('\u{1e900}', '\u{1e922}'), // Adlam
        ] {
            let upper = format!("C:\\Music\\{upper}É.mlp");
            let lower = format!("c:\\music\\{lower}é.MLP");
            assert!(ordinal_ignore_case(&upper, &lower));
            assert!(ordinal_ignore_case_cmp(&upper, &lower).is_eq());
            assert!(ordinal_ignore_case_cmp(&lower, &upper).is_eq());
        }
        assert!(!ordinal_ignore_case("Straße", "STRASSE"));
        assert!(ordinal_ignore_case_cmp("\u{10428}", "\u{10401}").is_lt());
        for (left, right) in [("ς", "Σ"), ("µ", "Μ"), ("ϐ", "Β"), ("ᾀ", "ᾈ")] {
            assert!(ordinal_ignore_case(left, right));
        }
        for (left, right) in [("İ", "i"), ("ı", "I"), ("ſ", "S"), ("ẞ", "ß"), ("K", "k")] {
            assert!(!ordinal_ignore_case(left, right));
        }
        assert!(ordinal_ignore_case_cmp("\u{10400}", "\u{ffff}").is_gt());
    }
}
