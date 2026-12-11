use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::Cell,
    env,
    ffi::{OsStr, c_void},
    os::windows::ffi::OsStrExt,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    ptr,
    rc::Rc,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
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

fn fonts_directory() -> PathBuf {
    env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("Fonts")
}

/// Prefer `Segoe UI Variable` on Windows 11 and fall back cleanly to `Segoe UI`
/// on Windows 10 where the variable optical-size font is not installed.
pub(crate) fn ui_font_family() -> &'static str {
    static FAMILY: OnceLock<&'static str> = OnceLock::new();
    FAMILY.get_or_init(|| {
        if fonts_directory().join("SegUIVar.ttf").is_file() {
            "Segoe UI Variable"
        } else {
            "Segoe UI"
        }
    })
}

/// Prefer `Cascadia Mono` on Windows 11 for log output and fall back to
/// `Consolas` when absent.
pub(crate) fn mono_font_family() -> &'static str {
    static FAMILY: OnceLock<&'static str> = OnceLock::new();
    FAMILY.get_or_init(|| {
        if fonts_directory().join("CascadiaMono.ttf").is_file() {
            "Cascadia Mono"
        } else {
            "Consolas"
        }
    })
}

/// Read the live Windows "Choose your default app mode" setting
/// (`AppsUseLightTheme == 0` -> dark).
pub(crate) fn system_prefers_dark() -> bool {
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
    let root_key = isize::try_from(0x8000_0001_u32.cast_signed()).unwrap_or(-2_147_483_647);
    let hkey_current_user = root_key as *mut c_void;
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    let status = unsafe {
        RegGetValueW(
            hkey_current_user,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&raw mut data).cast(),
            &raw mut size,
        )
    };
    status == 0 && data == 0
}

/// Respect Windows *Settings -> Accessibility -> Visual effects -> Animation effects*.
pub(crate) fn client_animations_enabled() -> bool {
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    ok == 0 || enabled != 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HighContrastPalette {
    pub window: [u8; 3],
    pub text: [u8; 3],
    pub disabled_text: [u8; 3],
    pub highlight: [u8; 3],
    pub highlight_text: [u8; 3],
    pub button_face: [u8; 3],
    pub button_text: [u8; 3],
    pub hotlight: [u8; 3],
}

impl HighContrastPalette {
    pub(crate) fn is_dark(&self) -> bool {
        is_color_dark(self.window)
    }
}

#[repr(C)]
struct HighContrastW {
    cb_size: u32,
    dw_flags: u32,
    lpsz_default_scheme: *mut u16,
}

const fn rgb_from_colorref(color: u32) -> [u8; 3] {
    let [r, g, b, _] = color.to_le_bytes();
    [r, g, b]
}

fn is_color_dark([r, g, b]: [u8; 3]) -> bool {
    u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 < 128_000
}

fn sys_rgb(index: i32) -> [u8; 3] {
    rgb_from_colorref(unsafe { GetSysColor(index) })
}

/// Query active Windows Contrast Themes (`SPI_GETHIGHCONTRAST`) and system colors.
pub(crate) fn high_contrast_palette() -> Option<HighContrastPalette> {
    const SPI_GETHIGHCONTRAST: u32 = 0x0042;
    const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;
    let size = u32::try_from(size_of::<HighContrastW>()).unwrap_or(16);
    let mut info = HighContrastW {
        cb_size: size,
        dw_flags: 0,
        lpsz_default_scheme: ptr::null_mut(),
    };
    let ok = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut info).cast(), 0) };
    if ok == 0 || (info.dw_flags & HCF_HIGHCONTRASTON) == 0 {
        return None;
    }
    Some(HighContrastPalette {
        window: sys_rgb(5),          // COLOR_WINDOW
        text: sys_rgb(8),            // COLOR_WINDOWTEXT
        disabled_text: sys_rgb(17),  // COLOR_GRAYTEXT
        highlight: sys_rgb(13),      // COLOR_HIGHLIGHT
        highlight_text: sys_rgb(14), // COLOR_HIGHLIGHTTEXT
        button_face: sys_rgb(15),    // COLOR_BTNFACE
        button_text: sys_rgb(18),    // COLOR_BTNTEXT
        hotlight: sys_rgb(26),       // COLOR_HOTLIGHT
    })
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
const WM_SYSCOLORCHANGE: u32 = 0x0015;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_NCDESTROY: u32 = 0x0082;
const WM_TIMER: u32 = 0x0113;
const WM_ENTERSIZEMOVE: u32 = 0x0231;
const WM_EXITSIZEMOVE: u32 = 0x0232;
const WM_THEMECHANGED: u32 = 0x031A;
const SIZE_RESTORED: usize = 0;
const RDW_INTERNALPAINT: u32 = 0x0002;
const RESIZE_SUBCLASS_ID: usize = 0x4456_4441;
const RESIZE_TIMER_ID: usize = 0x4456_4442;
const RESIZE_TIMER_INTERVAL_MS: u32 = 10;

static VISUAL_ENV_DIRTY: AtomicBool = AtomicBool::new(false);

pub(crate) fn take_visual_env_dirty() -> bool {
    VISUAL_ENV_DIRTY.swap(false, Ordering::AcqRel)
}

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
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
            VISUAL_ENV_DIRTY.store(true, Ordering::Release);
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SystemBackdrop {
    None = 1,
    Mica = 2,
    MicaAlt = 4,
}

/// Configure Windows 11 rounded corners, immersive dark title bar, and
/// Mica / Mica Alt system backdrop. Disables translucent backdrop automatically
/// when a Windows High Contrast theme is active.
///
/// The D3D window uses `WS_EX_NOREDIRECTIONBITMAP` with `DirectComposition`, so
/// `DwmExtendFrameIntoClientArea(-1)` is intentionally omitted: extending the
/// glass frame into the client area causes maximized caption-button hover
/// highlights to bleed past the title bar into the client area.
pub(crate) fn apply_system_backdrop(
    window: &slint::Window,
    dark: bool,
    high_contrast: bool,
    backdrop: SystemBackdrop,
) -> bool {
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: i32 = 2;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;

    set_dark_title_bar(window, dark);
    let Some(hwnd) = window_hwnd(window) else {
        return false;
    };
    let i32_bytes = u32::try_from(size_of::<i32>()).unwrap_or(4);
    let corner = DWMWCP_ROUND;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            i32_bytes,
        )
    };

    if high_contrast || backdrop == SystemBackdrop::None {
        let none = SystemBackdrop::None as i32;
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const none).cast(),
                i32_bytes,
            )
        };
        return false;
    }

    let requested = backdrop as i32;
    let applied = (unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const requested).cast(),
            i32_bytes,
        )
    }) == 0;
    if applied {
        return true;
    }
    if backdrop == SystemBackdrop::MicaAlt {
        let fallback = SystemBackdrop::Mica as i32;
        if (unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const fallback).cast(),
                i32_bytes,
            )
        }) == 0
        {
            return true;
        }
    }
    false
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

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(
        hkey: *mut c_void,
        subkey: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        data_bytes: *mut u32,
    ) -> i32;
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
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, win_ini: u32) -> i32;
    fn GetSysColor(index: i32) -> u32;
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
    use super::{
        client_animations_enabled, high_contrast_palette, is_color_dark, mono_font_family,
        rgb_from_colorref, system_prefers_dark, ui_font_family, unpack_size,
    };

    #[test]
    fn unpack_size_extracts_low_and_high_words() {
        let lparam = isize::try_from((0x02D0_usize << 16) | 0x044C_usize).unwrap();
        assert_eq!(unpack_size(lparam), (1100, 720));
        assert_eq!(unpack_size(0), (0, 0));
    }

    #[test]
    fn colorref_decoding_and_luminance_match_win32_bgr_order() {
        assert_eq!(rgb_from_colorref(0x00CC_7800), [0x00, 0x78, 0xCC]);
        assert!(is_color_dark([0x20, 0x20, 0x20]));
        assert!(!is_color_dark([0xF3, 0xF3, 0xF3]));
    }

    #[test]
    fn system_theme_accessibility_and_font_probes_succeed() {
        let _ = system_prefers_dark();
        let _ = client_animations_enabled();
        let _ = high_contrast_palette();
        assert!(matches!(ui_font_family(), "Segoe UI Variable" | "Segoe UI"));
        assert!(matches!(mono_font_family(), "Cascadia Mono" | "Consolas"));
    }
}
