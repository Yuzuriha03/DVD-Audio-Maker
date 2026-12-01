use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{ffi::c_void, path::Path, ptr};

pub(crate) fn wide(value: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub(crate) fn default_ui_language() -> u16 {
    unsafe { GetUserDefaultUILanguage() }
}

pub(crate) fn local_time() -> (u16, u16, u16) {
    let mut value = [0u16; 8];
    unsafe { GetLocalTime(&raw mut value) };
    (value[4], value[5], value[6])
}

pub(crate) fn open_path(path: &Path) -> Result<(), String> {
    open_target(&path.to_string_lossy())
}

pub(crate) fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS links are allowed".into());
    }
    open_target(url)
}

fn open_target(target: &str) -> Result<(), String> {
    let verb = wide("open");
    let target = wide(target);
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            ptr::null(),
            ptr::null(),
            5,
        )
    };
    if result as usize > 32 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error().to_string())
    }
}

fn window_hwnd(window: &slint::Window) -> Option<*mut c_void> {
    let window_handle = window.window_handle();
    let raw = window_handle.window_handle().ok()?;
    let RawWindowHandle::Win32(handle) = raw.as_raw() else {
        return None;
    };
    Some(handle.hwnd.get() as *mut c_void)
}

pub(crate) fn set_dark_title_bar(window: &slint::Window, dark: bool) {
    let Some(hwnd) = window_hwnd(window) else {
        return;
    };
    let value = i32::from(dark);
    for attribute in [20, 19] {
        if unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attribute,
                (&raw const value).cast(),
                u32::try_from(size_of::<i32>()).unwrap_or(4),
            )
        } == 0
        {
            break;
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SystemBackdrop {
    Mica = 2,
    Acrylic = 3,
}

pub(crate) fn apply_system_backdrop(
    window: &slint::Window,
    dark: bool,
    backdrop: SystemBackdrop,
) -> bool {
    set_dark_title_bar(window, dark);
    let Some(hwnd) = window_hwnd(window) else {
        return false;
    };
    let value = backdrop as i32;
    (unsafe {
        DwmSetWindowAttribute(
            hwnd,
            38,
            (&raw const value).cast(),
            u32::try_from(size_of::<i32>()).unwrap_or(4),
        )
    }) == 0
}

struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

pub(crate) fn set_clipboard_text(text: &str) -> Result<(), String> {
    let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    if unsafe { OpenClipboard(ptr::null_mut()) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let _clipboard = ClipboardGuard;
    unsafe { EmptyClipboard() };
    let bytes = data
        .len()
        .checked_mul(2)
        .ok_or("Clipboard text is too large")?;
    let handle = unsafe { GlobalAlloc(0x42, bytes) };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let destination = unsafe { GlobalLock(handle).cast::<u16>() };
    if destination.is_null() {
        unsafe { GlobalFree(handle) };
        return Err(std::io::Error::last_os_error().to_string());
    }
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), destination, data.len()) };
    unsafe { GlobalUnlock(handle) };
    if unsafe { SetClipboardData(13, handle) }.is_null() {
        unsafe { GlobalFree(handle) };
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
    fn GetLocalTime(value: *mut [u16; 8]);
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalLock(memory: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(memory: *mut c_void) -> i32;
    fn GlobalFree(memory: *mut c_void) -> *mut c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(owner: *mut c_void) -> i32;
    fn EmptyClipboard() -> i32;
    fn CloseClipboard() -> i32;
    fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        owner: *mut c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> *mut c_void;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut c_void,
        attribute: u32,
        value: *const c_void,
        size: u32,
    ) -> i32;
}
