use std::ffi::c_void;
pub type Handle = *mut c_void;
#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleFileNameW(module: Handle, path: *mut u16, size: u32) -> u32;
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
}
#[must_use]
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[cfg(windows)]
#[must_use]
/// Resolve the path of an already-loaded module.
///
/// # Panics
/// Panics only if the fixed 32,768-element buffer cannot fit in `u32`.
pub fn module_path(name: &str) -> Option<String> {
    let wide_name = wide(name);
    let module = unsafe { GetModuleHandleW(wide_name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 32768];
    let capacity = u32::try_from(buf.len()).expect("module path buffer fits in u32");
    let len = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), capacity) };
    if len == 0 || len as usize >= buf.len() {
        return None;
    }
    buf.truncate(len as usize);
    Some(String::from_utf16_lossy(&buf))
}
#[cfg(not(windows))]
#[must_use]
/// Resolve the path of the running module (Android/Linux: the executable itself).
pub fn module_path(_name: &str) -> Option<String> {
    std::env::current_exe()
        .ok()
        .map(|path| path.to_string_lossy().into_owned())
}

static ACTIVE_MEDIA_JOBS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) struct MediaJobGuard;
impl Drop for MediaJobGuard {
    fn drop(&mut self) {
        ACTIVE_MEDIA_JOBS.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

pub(crate) fn media_job() -> MediaJobGuard {
    ACTIVE_MEDIA_JOBS.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    MediaJobGuard
}

fn workers_for(processors: usize, jobs: usize) -> i32 {
    let workers = processors
        .max(1)
        .div_ceil(jobs.max(1))
        .min(i32::MAX as usize);
    i32::try_from(workers).expect("worker count is clamped to i32")
}

pub fn workers() -> i32 {
    let processors = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let jobs = ACTIVE_MEDIA_JOBS.load(std::sync::atomic::Ordering::Acquire);
    workers_for(processors, jobs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codec_workers_share_processors_between_active_media_jobs() {
        assert_eq!(workers_for(8, 0), 8);
        assert_eq!(workers_for(8, 1), 8);
        assert_eq!(workers_for(8, 2), 4);
        assert_eq!(workers_for(8, 3), 3);
        assert_eq!(workers_for(8, 8), 1);
        assert_eq!(workers_for(16, 5), 4);
        assert_eq!(workers_for(1, 16), 1);
    }
}
