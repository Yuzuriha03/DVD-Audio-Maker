//! Small platform abstraction over Win32 file-detail APIs.
#[cfg(windows)]
pub use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

#[cfg(not(windows))]
pub trait OpenOptionsExt {
    fn share_mode(&mut self, value: u32) -> &mut Self;
    fn custom_flags(&mut self, value: i32) -> &mut Self;
}

#[cfg(not(windows))]
impl OpenOptionsExt for std::fs::OpenOptions {
    fn share_mode(&mut self, _value: u32) -> &mut Self {
        self
    }
    fn custom_flags(&mut self, _value: i32) -> &mut Self {
        self
    }
}

#[cfg(not(windows))]
pub trait MetadataExt {
    fn file_size(&self) -> u64;
    fn last_write_time(&self) -> u64;
    fn file_attributes(&self) -> u32;
}

#[cfg(not(windows))]
fn unix_duration_to_filetime_ticks(duration: std::time::Duration) -> u64 {
    const UNIX_TO_FILETIME_TICKS: u128 = 116_444_736_000_000_000;
    let ticks = (duration.as_nanos() / 100).saturating_add(UNIX_TO_FILETIME_TICKS);
    u64::try_from(ticks).unwrap_or(u64::MAX)
}

#[cfg(not(windows))]
impl MetadataExt for std::fs::Metadata {
    fn file_size(&self) -> u64 {
        self.len()
    }

    fn last_write_time(&self) -> u64 {
        self.modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, unix_duration_to_filetime_ticks)
    }

    fn file_attributes(&self) -> u32 {
        // FILE_ATTRIBUTE_REPARSE_POINT equivalent: symlinks are the only
        // reparse-like entries on this platform.
        if self.file_type().is_symlink() {
            0x400
        } else {
            0
        }
    }
}

/// External author/runtime library directory that the shared canonical disc
/// signature must hash.
///
/// Windows packages keep author/media libraries next to the executable. Android
/// links those components statically, so there is no readable external library
/// directory there; returning `None` lets the one shared canonical
/// implementation keep strict permission errors for directories that *are*
/// provided (it never suppresses `EACCES` for a real directory).
#[must_use]
pub fn author_library_directory(executable: &std::path::Path) -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        executable.parent().map(std::path::Path::to_path_buf)
    }
    #[cfg(not(windows))]
    {
        let _ = executable;
        None
    }
}

#[cfg(all(test, not(windows)))]
mod unix_timestamp_tests {
    use super::{MetadataExt, unix_duration_to_filetime_ticks};
    use crate::workspace::Workspace;
    use std::fs::{self, FileTimes};
    use std::path::Path;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn non_windows_last_write_time_uses_windows_filetime_epoch_and_ticks() {
        assert_eq!(
            unix_duration_to_filetime_ticks(Duration::ZERO),
            116_444_736_000_000_000
        );
        assert_eq!(
            unix_duration_to_filetime_ticks(Duration::new(5, 350)),
            116_444_736_050_000_003
        );

        let workspace = Workspace::create(Path::new("unused"), false).unwrap();
        let path = workspace.path().join("stamp.bin");
        let file = fs::File::create(&path).unwrap();
        // 1970-01-01T00:00:05Z -> 116_444_736_000_000_000 + 50_000_000 ticks.
        file.set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(5)))
            .unwrap();
        drop(file);

        let ticks = fs::metadata(&path).unwrap().last_write_time();
        assert_eq!(ticks, 116_444_736_050_000_000);
    }
}

#[cfg(test)]
mod provider_tests {
    use super::author_library_directory;
    use std::path::Path;

    #[test]
    fn external_author_libraries_are_platform_specific() {
        let executable = Path::new("/some/app/bin/tool");
        let resolved = author_library_directory(executable);
        #[cfg(windows)]
        assert_eq!(resolved.as_deref(), executable.parent());
        #[cfg(not(windows))]
        assert!(
            resolved.is_none(),
            "statically linked layout has no library directory"
        );
    }
}
