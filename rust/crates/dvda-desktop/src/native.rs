use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::Cell,
    ffi::{OsStr, c_void},
    os::windows::ffi::OsStrExt,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    ptr,
    rc::Rc,
};

pub(crate) fn wide(value: &str) -> Vec<u16> {
    wide_os(OsStr::new(value))
}

fn wide_os(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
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
    open_target(path.as_os_str())
}

pub(crate) fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS links are allowed".into());
    }
    open_target(OsStr::new(url))
}

fn open_target(target: &OsStr) -> Result<(), String> {
    let verb = wide("open");
    let target = wide_os(target);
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

pub(crate) fn has_window_hwnd(window: &slint::Window) -> bool {
    window_hwnd(window).is_some()
}

const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_NCDESTROY: u32 = 0x0082;
const WM_TIMER: u32 = 0x0113;
const WM_ENTERSIZEMOVE: u32 = 0x0231;
const WM_EXITSIZEMOVE: u32 = 0x0232;
const SIZE_RESTORED: usize = 0;
const RDW_INTERNALPAINT: u32 = 0x0002;
const RESIZE_SUBCLASS_ID: usize = 0x4456_4441;
const RESIZE_TIMER_ID: usize = 0x4456_4442;
const RESIZE_TIMER_INTERVAL_MS: u32 = 10;

struct ResizeState {
    destroyed: Cell<bool>,
    ticking_enabled: Cell<bool>,
    in_size_move: Cell<bool>,
    flushing_size: Cell<bool>,
    pending_size: Cell<Option<(usize, isize)>>,
    last_dispatched_size: Cell<Option<(u32, u32)>>,
    on_tick: Box<dyn Fn() -> bool>,
}

impl ResizeState {
    fn tick(&self) -> bool {
        if self.destroyed.get() || !self.ticking_enabled.get() {
            return false;
        }
        match catch_unwind(AssertUnwindSafe(&self.on_tick)) {
            Ok(animating) => animating,
            Err(payload) => {
                self.ticking_enabled.set(false);
                // A custom panic payload may itself panic when dropped.
                std::mem::forget(payload);
                false
            }
        }
    }
}

fn unpack_size(lparam: isize) -> (u32, u32) {
    let bits = usize::from_ne_bytes(lparam.to_ne_bytes());
    let width = u32::try_from(bits & 0xFFFF).unwrap_or(0);
    let height = u32::try_from((bits >> 16) & 0xFFFF).unwrap_or(0);
    (width, height)
}

fn flush_pending_size(hwnd: *mut c_void, state: &ResizeState) {
    let Some((saved_wparam, saved_lparam)) = state.pending_size.take() else {
        return;
    };
    let size = unpack_size(saved_lparam);
    if state.last_dispatched_size.get() == Some(size) {
        return;
    }
    state.last_dispatched_size.set(Some(size));
    state.flushing_size.set(true);
    let _ = unsafe { DefSubclassProc(hwnd, WM_SIZE, saved_wparam, saved_lparam) };
    state.flushing_size.set(false);
}

/// Coalesces rapid `WM_SIZE` bursts during a Win32 modal resize loop into a
/// single swapchain resize right before `WM_PAINT`, and keeps Slint timers and
/// Fluent animations ticking while the border is held.
unsafe extern "system" fn resize_subclass_proc(
    hwnd: *mut c_void,
    msg: u32,
    wparam: usize,
    lparam: isize,
    uid_subclass: usize,
    ref_data: usize,
) -> isize {
    let state_ptr = ref_data as *const ResizeState;
    if state_ptr.is_null() {
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }
    // The registration owns a strong reference on this window thread. Hold
    // another one until this call returns, even if dispatch destroys the window.
    let state = unsafe {
        Rc::increment_strong_count(state_ptr);
        Rc::from_raw(state_ptr)
    };
    match msg {
        WM_ENTERSIZEMOVE => {
            state.in_size_move.set(true);
            let _ =
                unsafe { SetTimer(hwnd, RESIZE_TIMER_ID, RESIZE_TIMER_INTERVAL_MS, ptr::null()) };
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_SIZE => {
            let size = unpack_size(lparam);
            if state.in_size_move.get()
                && !state.flushing_size.get()
                && wparam == SIZE_RESTORED
                && size.0 > 0
                && size.1 > 0
            {
                state.pending_size.set(Some((wparam, lparam)));
                let _ = unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                return 0;
            }
            state.pending_size.set(None);
            state.last_dispatched_size.set(Some(size));
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_PAINT => {
            flush_pending_size(hwnd, &state);
            if state.in_size_move.get() {
                let _ = state.tick();
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER if wparam == RESIZE_TIMER_ID => {
            if state.in_size_move.get() {
                let animating = state.tick();
                if !state.destroyed.get() && (animating || state.pending_size.get().is_some()) {
                    let _ = unsafe {
                        RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INTERNALPAINT)
                    };
                }
            }
            0
        }
        WM_EXITSIZEMOVE => {
            state.in_size_move.set(false);
            let _ = unsafe { KillTimer(hwnd, RESIZE_TIMER_ID) };
            let had_pending = state.pending_size.get().is_some();
            flush_pending_size(hwnd, &state);
            let animating = state.tick();
            if !state.destroyed.get() && (had_pending || animating) {
                let _ =
                    unsafe { RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INTERNALPAINT) };
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_NCDESTROY => {
            if !state.destroyed.replace(true) {
                let _ =
                    unsafe { RemoveWindowSubclass(hwnd, Some(resize_subclass_proc), uid_subclass) };
                let _ = unsafe { KillTimer(hwnd, RESIZE_TIMER_ID) };
                drop(unsafe { Rc::from_raw(state_ptr) });
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

pub(crate) fn install_smooth_resize(
    window: &slint::Window,
    on_tick: Box<dyn Fn() -> bool>,
) -> bool {
    let Some(hwnd) = window_hwnd(window) else {
        return false;
    };
    if unsafe { GetWindowThreadProcessId(hwnd, ptr::null_mut()) } != unsafe { GetCurrentThreadId() }
    {
        return false;
    }
    let mut existing = 0usize;
    if unsafe {
        GetWindowSubclass(
            hwnd,
            Some(resize_subclass_proc),
            RESIZE_SUBCLASS_ID,
            &raw mut existing,
        )
    } != 0
    {
        return true;
    }
    let state = Rc::into_raw(Rc::new(ResizeState {
        destroyed: Cell::new(false),
        ticking_enabled: Cell::new(true),
        in_size_move: Cell::new(false),
        flushing_size: Cell::new(false),
        pending_size: Cell::new(None),
        last_dispatched_size: Cell::new(None),
        on_tick,
    }));
    if unsafe {
        SetWindowSubclass(
            hwnd,
            Some(resize_subclass_proc),
            RESIZE_SUBCLASS_ID,
            state as usize,
        )
    } == 0
    {
        drop(unsafe { Rc::from_raw(state) });
        return false;
    }
    true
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

struct ClipboardMemory(*mut c_void);

impl Drop for ClipboardMemory {
    fn drop(&mut self) {
        unsafe { GlobalFree(self.0) };
    }
}

pub(crate) fn set_clipboard_text(window: &slint::Window, text: &str) -> Result<(), String> {
    let owner = window_hwnd(window).ok_or("Clipboard owner window is unavailable")?;
    let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = data
        .len()
        .checked_mul(2)
        .ok_or("Clipboard text is too large")?;
    let handle = unsafe { GlobalAlloc(0x42, bytes) };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let memory = ClipboardMemory(handle);
    let destination = unsafe { GlobalLock(handle).cast::<u16>() };
    if destination.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), destination, data.len()) };
    unsafe { GlobalUnlock(handle) };
    if unsafe { OpenClipboard(owner) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let _clipboard = ClipboardGuard;
    if unsafe { EmptyClipboard() } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    if unsafe { SetClipboardData(13, handle) }.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    std::mem::forget(memory);
    Ok(())
}

type SubclassProc = unsafe extern "system" fn(
    hwnd: *mut c_void,
    msg: u32,
    wparam: usize,
    lparam: isize,
    uid_subclass: usize,
    ref_data: usize,
) -> isize;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetUserDefaultUILanguage() -> u16;
    fn GetLocalTime(value: *mut [u16; 8]);
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalLock(memory: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(memory: *mut c_void) -> i32;
    fn GlobalFree(memory: *mut c_void) -> *mut c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowThreadProcessId(hwnd: *mut c_void, process_id: *mut u32) -> u32;
    fn SetTimer(
        hwnd: *mut c_void,
        id_event: usize,
        elapse_ms: u32,
        timer_func: *const c_void,
    ) -> usize;
    fn KillTimer(hwnd: *mut c_void, id_event: usize) -> i32;
    fn InvalidateRect(hwnd: *mut c_void, rect: *const c_void, erase: i32) -> i32;
    fn RedrawWindow(
        hwnd: *mut c_void,
        rect: *const c_void,
        update_region: *mut c_void,
        flags: u32,
    ) -> i32;
    fn OpenClipboard(owner: *mut c_void) -> i32;
    fn EmptyClipboard() -> i32;
    fn CloseClipboard() -> i32;
    fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(
        hwnd: *mut c_void,
        subclass_proc: Option<SubclassProc>,
        uid_subclass: usize,
        ref_data: usize,
    ) -> i32;
    fn GetWindowSubclass(
        hwnd: *mut c_void,
        subclass_proc: Option<SubclassProc>,
        uid_subclass: usize,
        ref_data: *mut usize,
    ) -> i32;
    fn RemoveWindowSubclass(
        hwnd: *mut c_void,
        subclass_proc: Option<SubclassProc>,
        uid_subclass: usize,
    ) -> i32;
    fn DefSubclassProc(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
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

#[cfg(test)]
mod tests {
    use super::unpack_size;

    #[test]
    fn unpack_size_extracts_low_and_high_words() {
        let lparam = isize::try_from((0x02D0_usize << 16) | 0x044C_usize).unwrap();
        assert_eq!(unpack_size(lparam), (1100, 720));
        assert_eq!(unpack_size(0), (0, 0));
    }
}
