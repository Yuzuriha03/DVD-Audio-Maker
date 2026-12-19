use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::Cell,
    env,
    ffi::{OsStr, OsString, c_void},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        process::CommandExt,
    },
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::{Command, Stdio},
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

pub(crate) fn wide_os(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

static FOLDERID_DOWNLOADS: Guid = Guid {
    data1: 0x374D_E290,
    data2: 0x123F,
    data3: 0x4565,
    data4: [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B],
};

fn take_known_folder_string(raw: *mut u16) -> String {
    // SAFETY: `raw` is a non-null, null-terminated UTF-16 string allocated by
    // SHGetKnownFolderPath with CoTaskMemAlloc and transferred to this helper.
    let value = unsafe {
        let mut length = 0usize;
        while *raw.add(length) != 0 {
            length += 1;
        }
        let value = OsString::from_wide(std::slice::from_raw_parts(raw, length));
        CoTaskMemFree(raw.cast());
        value
    };
    value.to_string_lossy().into_owned()
}

pub(crate) fn downloads_dir() -> PathBuf {
    let mut raw: *mut u16 = ptr::null_mut();
    // SAFETY: `FOLDERID_DOWNLOADS` is a valid known-folder ID, no token is
    // needed, and `raw` points to writable storage for the allocated string.
    let result = unsafe {
        SHGetKnownFolderPath(
            &raw const FOLDERID_DOWNLOADS,
            0,
            ptr::null_mut(),
            &raw mut raw,
        )
    };
    if result >= 0 && !raw.is_null() {
        let path = PathBuf::from(take_known_folder_string(raw));
        if !path.as_os_str().is_empty() {
            return path;
        }
    } else if !raw.is_null() {
        // SAFETY: any non-null output from SHGetKnownFolderPath is owned by
        // the caller even when the call reports an error.
        unsafe { CoTaskMemFree(raw.cast()) };
    }
    if let Some(profile) = env::var_os("USERPROFILE").filter(|value| !value.is_empty()) {
        return PathBuf::from(profile).join("Downloads");
    }
    std::env::temp_dir()
}

pub(crate) fn default_ui_language() -> u16 {
    // SAFETY: querying the process UI language has no pointer preconditions.
    unsafe { GetUserDefaultUILanguage() }
}

pub(crate) fn local_time() -> (u16, u16, u16) {
    let mut value = [0u16; 8];
    // SAFETY: `value` is a writable SYSTEMTIME-sized output buffer.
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

fn hkey_current_user() -> *mut c_void {
    let root_key = isize::try_from(0x8000_0001_u32.cast_signed()).unwrap_or(-2_147_483_647);
    root_key as *mut c_void
}

/// Read the live Windows "Choose your default app mode" setting
/// (`AppsUseLightTheme == 0` -> dark).
pub(crate) fn system_prefers_dark() -> bool {
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: all strings are NUL-terminated and live, and `data`/`size` are
    // writable outputs with the advertised DWORD capacity.
    let status = unsafe {
        RegGetValueW(
            hkey_current_user(),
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

/// Seven-tone Windows accent ramp matching `HKCU\...\Explorer\Accent\AccentPalette`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AccentPalette {
    pub light3: [u8; 3],
    pub light2: [u8; 3],
    pub light1: [u8; 3],
    pub base: [u8; 3],
    pub dark1: [u8; 3],
    pub dark2: [u8; 3],
    pub dark3: [u8; 3],
}

impl AccentPalette {
    /// Default Windows 11 Fluent blue accent ramp used as a safe fallback.
    pub(crate) const fn default_blue() -> Self {
        Self {
            light3: [0x99, 0xEB, 0xFF],
            light2: [0x60, 0xCD, 0xFF],
            light1: [0x4C, 0xC2, 0xFF],
            base: [0x00, 0x78, 0xD4],
            dark1: [0x00, 0x5F, 0xB8],
            dark2: [0x00, 0x3E, 0x92],
            dark3: [0x00, 0x1A, 0x68],
        }
    }

    /// Decode the 32-byte `AccentPalette` `REG_BINARY` value (7 `RGBX` steps + trailing entry).
    pub(crate) fn from_registry_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 28 || bytes[..28].iter().all(|&channel| channel == 0) {
            return None;
        }
        Some(Self {
            light3: [bytes[0], bytes[1], bytes[2]],
            light2: [bytes[4], bytes[5], bytes[6]],
            light1: [bytes[8], bytes[9], bytes[10]],
            base: [bytes[12], bytes[13], bytes[14]],
            dark1: [bytes[16], bytes[17], bytes[18]],
            dark2: [bytes[20], bytes[21], bytes[22]],
            dark3: [bytes[24], bytes[25], bytes[26]],
        })
    }

    /// Synthesize a 7-step tonal ramp when only a single base `DWM\AccentColor` is available.
    pub(crate) fn from_base_rgb(base: [u8; 3]) -> Self {
        let (hue, saturation, lightness) = rgb_to_hsl(base);
        let lighter = |factor: f32| {
            let target = (0.90 - lightness)
                .mul_add(factor, lightness)
                .clamp(0.12, 0.90);
            hsl_to_rgb(hue, saturation, target)
        };
        let darker = |factor: f32| {
            let target = (0.10 - lightness)
                .mul_add(factor, lightness)
                .clamp(0.10, 0.88);
            hsl_to_rgb(hue, saturation, target)
        };
        Self {
            light3: lighter(0.68),
            light2: lighter(0.46),
            light1: lighter(0.25),
            base,
            dark1: darker(0.20),
            dark2: darker(0.42),
            dark3: darker(0.66),
        }
    }

    pub(crate) const fn light_fill(self) -> [u8; 3] {
        self.dark1
    }

    pub(crate) const fn light_text(self) -> [u8; 3] {
        self.dark2
    }

    pub(crate) const fn dark_fill(self) -> [u8; 3] {
        self.light2
    }

    pub(crate) const fn dark_text(self) -> [u8; 3] {
        self.light3
    }
}

fn srgb_channel_to_linear(channel: u8) -> f32 {
    let normalized = f32::from(channel) / 255.0;
    if normalized <= 0.04045 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance([red, green, blue]: [u8; 3]) -> f32 {
    let lin_red = srgb_channel_to_linear(red);
    let lin_green = srgb_channel_to_linear(green);
    let lin_blue = srgb_channel_to_linear(blue);
    0.2126_f32.mul_add(lin_red, 0.7152_f32.mul_add(lin_green, 0.0722 * lin_blue))
}

/// Choose pure black or pure white foreground ink maximizing WCAG 2.1 contrast
/// against `background`.
pub(crate) fn contrast_text_rgb(background: [u8; 3]) -> [u8; 3] {
    // Threshold sqrt(1.05 * 0.05) - 0.05 where white and black contrast ratios are equal.
    if relative_luminance(background) > 0.1791 {
        [0x00, 0x00, 0x00]
    } else {
        [0xFF, 0xFF, 0xFF]
    }
}

/// Choose crisp white or dark ink for large bold icon glyphs (WCAG 1.4.11 >= 3.0:1),
/// keeping vibrant Fluent badges white and switching to dark ink on bright yellow/pastel accents.
pub(crate) fn contrast_graphic_rgb(background: [u8; 3]) -> [u8; 3] {
    if relative_luminance(background) > 0.34 {
        [0x10, 0x10, 0x10]
    } else {
        [0xFF, 0xFF, 0xFF]
    }
}

fn rgb_to_hsl([red, green, blue]: [u8; 3]) -> (f32, f32, f32) {
    let rf = f32::from(red) / 255.0;
    let gf = f32::from(green) / 255.0;
    let bf = f32::from(blue) / 255.0;
    let max_val = rf.max(gf).max(bf);
    let min_val = rf.min(gf).min(bf);
    let lightness = f32::midpoint(max_val, min_val);
    let delta = max_val - min_val;
    if delta < 1e-6 {
        return (0.0, 0.0, lightness);
    }
    let denom = 1.0 - 2.0_f32.mul_add(lightness, -1.0).abs();
    let saturation = if denom > 1e-6 {
        (delta / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut hue = if (max_val - rf).abs() < 1e-6 {
        ((gf - bf) / delta) % 6.0
    } else if (max_val - gf).abs() < 1e-6 {
        (bf - rf) / delta + 2.0
    } else {
        (rf - gf) / delta + 4.0
    };
    if hue < 0.0 {
        hue += 6.0;
    }
    (hue * 60.0, saturation, lightness)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "channel value is clamped to 0.0..=1.0 and scaled to 0.0..=255.0 before rounding"
)]
fn unit_to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn hsl_to_rgb(hue_deg: f32, saturation: f32, lightness: f32) -> [u8; 3] {
    let sat = saturation.clamp(0.0, 1.0);
    let lum = lightness.clamp(0.0, 1.0);
    let chroma = (1.0 - 2.0_f32.mul_add(lum, -1.0).abs()) * sat;
    let sector = hue_deg.rem_euclid(360.0) / 60.0;
    let secondary = chroma * (1.0 - ((sector % 2.0) - 1.0).abs());
    let (red_p, green_p, blue_p) = if sector < 1.0 {
        (chroma, secondary, 0.0)
    } else if sector < 2.0 {
        (secondary, chroma, 0.0)
    } else if sector < 3.0 {
        (0.0, chroma, secondary)
    } else if sector < 4.0 {
        (0.0, secondary, chroma)
    } else if sector < 5.0 {
        (secondary, 0.0, chroma)
    } else {
        (chroma, 0.0, secondary)
    };
    let offset = 0.5_f32.mul_add(-chroma, lum);
    [
        unit_to_u8(red_p + offset),
        unit_to_u8(green_p + offset),
        unit_to_u8(blue_p + offset),
    ]
}

/// Read the live Windows system accent palette from `Explorer\Accent\AccentPalette`,
/// falling back to `DWM\AccentColor` and finally Windows 11 Fluent blue.
pub(crate) fn system_accent_palette() -> AccentPalette {
    const RRF_RT_REG_BINARY: u32 = 0x0000_0008;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    let accent_subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
    let palette_name = wide("AccentPalette");
    let mut raw_palette = [0u8; 32];
    let mut palette_size = u32::try_from(raw_palette.len()).unwrap_or(32);
    // SAFETY: all strings are NUL-terminated and live, and `raw_palette` is a
    // writable buffer whose byte capacity is supplied in `palette_size`.
    let status = unsafe {
        RegGetValueW(
            hkey_current_user(),
            accent_subkey.as_ptr(),
            palette_name.as_ptr(),
            RRF_RT_REG_BINARY,
            ptr::null_mut(),
            raw_palette.as_mut_ptr().cast(),
            &raw mut palette_size,
        )
    };
    if status == 0 {
        let len = usize::try_from(palette_size)
            .unwrap_or(0)
            .min(raw_palette.len());
        if let Some(palette) = AccentPalette::from_registry_bytes(&raw_palette[..len]) {
            return palette;
        }
    }

    let dwm_subkey = wide(r"Software\Microsoft\Windows\DWM");
    let color_name = wide("AccentColor");
    let mut color_dword: u32 = 0;
    let mut dword_size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: all strings are NUL-terminated and live, and `color_dword` is a
    // writable DWORD output whose byte capacity is supplied in `dword_size`.
    let dwm_status = unsafe {
        RegGetValueW(
            hkey_current_user(),
            dwm_subkey.as_ptr(),
            color_name.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&raw mut color_dword).cast(),
            &raw mut dword_size,
        )
    };
    if dwm_status == 0 && (color_dword & 0x00FF_FFFF) != 0 {
        return AccentPalette::from_base_rgb(rgb_from_colorref(color_dword));
    }

    AccentPalette::default_blue()
}

/// Respect Windows *Settings -> Accessibility -> Visual effects -> Animation effects*.
pub(crate) fn client_animations_enabled() -> bool {
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut enabled: i32 = 1;
    // SAFETY: `enabled` is a writable BOOL output for this query action.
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
    // SAFETY: GetSysColor reads only the numeric system color index.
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
    // SAFETY: `info` is initialized with the size of `HighContrastW` and is a
    // writable output for the SPI_GETHIGHCONTRAST query.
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
        return Err(std::io::Error::from_raw_os_error(87).to_string());
    }
    open_target(OsStr::new(url))
}

fn explorer_select_argument(path: &Path) -> OsString {
    let mut argument = OsString::from("/select,\"");
    argument.push(path.as_os_str());
    argument.push("\"");
    argument
}

pub(crate) fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    let root = env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or("Could not locate the Windows directory")?;
    Command::new(root.join("explorer.exe"))
        .raw_arg(explorer_select_argument(path))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}

fn open_target(target: &OsStr) -> Result<(), String> {
    const SEE_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
    let verb = wide("open");
    let target = wide_os(target);
    let mut info = ShellExecuteInfoW {
        cb_size: u32::try_from(size_of::<ShellExecuteInfoW>()).unwrap_or(0),
        f_mask: SEE_MASK_FLAG_NO_UI,
        hwnd: ptr::null_mut(),
        verb: verb.as_ptr(),
        file: target.as_ptr(),
        parameters: ptr::null(),
        directory: ptr::null(),
        show: 5,
        instance: ptr::null_mut(),
        id_list: ptr::null_mut(),
        class: ptr::null(),
        class_key: ptr::null_mut(),
        hot_key: 0,
        icon_or_monitor: ptr::null_mut(),
        process: ptr::null_mut(),
    };
    // SAFETY: SetLastError only writes the thread-local Win32 error value.
    unsafe { SetLastError(0) };
    // SAFETY: `info` is a fully initialized structure whose string pointers
    // reference the live `verb` and `target` buffers for this call.
    if unsafe { ShellExecuteExW(&raw mut info) } != 0 {
        Ok(())
    } else {
        let win32_code = std::io::Error::last_os_error()
            .raw_os_error()
            .and_then(|code| usize::try_from(code).ok())
            .unwrap_or(0);
        // ShellExecuteEx reports ordinary failures through GetLastError. Only
        // the legacy HINSTANCE slot can carry non-Win32 SE_ERR_* numbers.
        Err(shell_execute_error(win32_code, info.instance as usize))
    }
}

#[repr(C)]
struct ShellExecuteInfoW {
    cb_size: u32,
    f_mask: u32,
    hwnd: *mut c_void,
    verb: *const u16,
    file: *const u16,
    parameters: *const u16,
    directory: *const u16,
    show: i32,
    instance: *mut c_void,
    id_list: *mut c_void,
    class: *const u16,
    class_key: *mut c_void,
    hot_key: u32,
    icon_or_monitor: *mut c_void,
    process: *mut c_void,
}

/// Format the two error domains separately: `GetLastError` is a Win32 status,
/// while `SHELLEXECUTEINFO::hInstApp` may return a legacy `SE_ERR_*` number.
/// Values such as 26 and 32 mean different things in those domains.
fn shell_execute_error(win32_code: usize, legacy_shell_code: usize) -> String {
    const FORMAT_MESSAGE_FROM_SYSTEM: u32 = 0x0000_1000;
    const FORMAT_MESSAGE_IGNORE_INSERTS: u32 = 0x0000_0200;
    if win32_code == 0 {
        let detail = match legacy_shell_code {
            2 => "The file was not found.",
            3 => "The path was not found.",
            5 => "Access is denied.",
            8 => "The system is out of memory.",
            26 => "A sharing violation occurred.",
            27 => "The file association is incomplete.",
            28 => "The DDE transaction timed out.",
            29 => "The DDE transaction failed.",
            30 => "The DDE transaction is busy.",
            31 => "No application is associated with this file.",
            32 => "A required DLL was not found.",
            _ => return legacy_shell_code.to_string(),
        };
        return format!("{legacy_shell_code}: {detail}");
    }
    let mut buffer = [0_u16; 512];
    // SAFETY: `buffer` is a writable UTF-16 output of the advertised length,
    // and the system message table needs no source module handle.
    let length = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
            ptr::null(),
            u32::try_from(win32_code).unwrap_or(u32::MAX),
            0,
            buffer.as_mut_ptr(),
            u32::try_from(buffer.len()).unwrap_or(512),
            ptr::null(),
        )
    };
    let detail = usize::try_from(length).ok().and_then(|length| {
        let text = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]);
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    });
    detail.map_or_else(
        || win32_code.to_string(),
        |detail| format!("{win32_code}: {detail}"),
    )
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
const WM_DWMCOLORIZATIONCOLORCHANGED: u32 = 0x0320;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_APP_VISUAL_ENV_CHANGED: u32 = 0x8000 + 0x1D;
const WM_SETICON: u32 = 0x0080;
const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const SM_CXICON: i32 = 11;
const SM_CXSMICON: i32 = 49;
const SIZE_RESTORED: usize = 0;
const RDW_INTERNALPAINT: u32 = 0x0002;
const RESIZE_SUBCLASS_ID: usize = 0x4456_4441;
const RESIZE_TIMER_ID: usize = 0x4456_4442;
const RESIZE_TIMER_INTERVAL_MS: u32 = 10;
const ICON_SUBCLASS_ID: usize = 0x4456_4443;

static VISUAL_ENV_DIRTY: AtomicBool = AtomicBool::new(false);

pub(crate) fn take_visual_env_dirty() -> bool {
    VISUAL_ENV_DIRTY.swap(false, Ordering::AcqRel)
}

struct ResizeState {
    destroyed: Cell<bool>,
    ticking_enabled: Cell<bool>,
    visual_callback_enabled: Cell<bool>,
    in_size_loop: Cell<bool>,
    sizing: Cell<bool>,
    last_tick_animating: Cell<bool>,
    visual_wake_pending: Cell<bool>,
    flushing_size: Cell<bool>,
    pending_size: Cell<Option<(usize, isize)>>,
    last_dispatched_size: Cell<Option<(u32, u32)>>,
    on_tick: Box<dyn Fn() -> bool>,
    on_visual_env_changed: Box<dyn Fn()>,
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

    fn queue_visual_change(&self, hwnd: *mut c_void) {
        VISUAL_ENV_DIRTY.store(true, Ordering::Release);
        // SAFETY: `hwnd` is a live window handle used on its owning thread.
        if !self.visual_wake_pending.replace(true)
            && unsafe { PostMessageW(hwnd, WM_APP_VISUAL_ENV_CHANGED, 0, 0) } == 0
        {
            self.visual_wake_pending.set(false);
        }
    }

    fn notify_visual_environment(&self) {
        if self.destroyed.get() || !self.visual_callback_enabled.get() {
            return;
        }
        if let Err(payload) = catch_unwind(AssertUnwindSafe(&self.on_visual_env_changed)) {
            // A panicking callback must not poison the native window procedure.
            self.visual_callback_enabled.set(false);
            std::mem::forget(payload);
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
    // SAFETY: `hwnd` is the subclassed window currently dispatching this size.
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
        // SAFETY: no subclass state is registered, so forward to the default proc.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }
    // The registration owns a strong reference on this window thread. Hold
    // another one until this call returns, even if dispatch destroys the window.
    // SAFETY: `state_ptr` is the live Rc pointer registered by
    // `install_smooth_resize`; incrementing keeps the allocation valid across
    // re-entrant messages and `from_raw` adopts that extra reference.
    let state = unsafe {
        Rc::increment_strong_count(state_ptr);
        Rc::from_raw(state_ptr)
    };
    match msg {
        WM_ENTERSIZEMOVE => {
            state.in_size_loop.set(true);
            state.sizing.set(false);
            state.last_tick_animating.set(false);
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_DPICHANGED => {
            // The resize produced by applying the suggested DPI rectangle
            // must reach winit before it returns from the DPI change.
            flush_pending_size(hwnd, &state);
            let previous = state.flushing_size.replace(true);
            let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            state.flushing_size.set(previous);
            result
        }
        WM_SIZE => {
            let size = unpack_size(lparam);
            if state.in_size_loop.get()
                && !state.flushing_size.get()
                && wparam == SIZE_RESTORED
                && size.0 > 0
                && size.1 > 0
            {
                if !state.sizing.replace(true) {
                    let _ = unsafe {
                        SetTimer(hwnd, RESIZE_TIMER_ID, RESIZE_TIMER_INTERVAL_MS, ptr::null())
                    };
                }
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
            if state.sizing.get() {
                state.last_tick_animating.set(state.tick());
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER if wparam == RESIZE_TIMER_ID => {
            // Paint advances Slint's animation clock, so ticking here as well
            // would advance it twice for one presented frame.
            if state.sizing.get()
                && !state.destroyed.get()
                && (state.last_tick_animating.get() || state.pending_size.get().is_some())
            {
                let _ =
                    unsafe { RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INTERNALPAINT) };
            }
            0
        }
        WM_EXITSIZEMOVE => {
            let was_sizing = state.sizing.replace(false);
            state.in_size_loop.set(false);
            let _ = unsafe { KillTimer(hwnd, RESIZE_TIMER_ID) };
            let had_pending = state.pending_size.get().is_some();
            flush_pending_size(hwnd, &state);
            let animating = if was_sizing {
                let value = state.tick();
                state.last_tick_animating.set(value);
                value
            } else {
                false
            };
            if !state.destroyed.get() && (had_pending || animating) {
                let _ =
                    unsafe { RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INTERNALPAINT) };
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
            state.queue_visual_change(hwnd);
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_APP_VISUAL_ENV_CHANGED => {
            state.visual_wake_pending.set(false);
            state.notify_visual_environment();
            0
        }
        WM_NCDESTROY => {
            if !state.destroyed.replace(true) {
                // SAFETY: the window is being destroyed on its owning thread,
                // so removing the subclass and timer is valid once.
                let _ =
                    unsafe { RemoveWindowSubclass(hwnd, Some(resize_subclass_proc), uid_subclass) };
                let _ = unsafe { KillTimer(hwnd, RESIZE_TIMER_ID) };
                // SAFETY: release the strong reference stored in `ref_data`;
                // `destroyed` guarantees this runs only once.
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
    on_visual_env_changed: Box<dyn Fn()>,
) -> bool {
    let Some(hwnd) = window_hwnd(window) else {
        return false;
    };
    // SAFETY: both calls take a live HWND and return the owning thread id.
    if unsafe { GetWindowThreadProcessId(hwnd, ptr::null_mut()) } != unsafe { GetCurrentThreadId() }
    {
        return false;
    }
    let mut existing = 0usize;
    // SAFETY: `existing` is a writable output for the existing subclass check.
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
        visual_callback_enabled: Cell::new(true),
        in_size_loop: Cell::new(false),
        sizing: Cell::new(false),
        last_tick_animating: Cell::new(false),
        visual_wake_pending: Cell::new(false),
        flushing_size: Cell::new(false),
        pending_size: Cell::new(None),
        last_dispatched_size: Cell::new(None),
        on_tick,
        on_visual_env_changed,
    }));
    // SAFETY: registers the live `Rc` pointer for this window thread; the
    // subclass owns the strong reference until WM_NCDESTROY releases it.
    if unsafe {
        SetWindowSubclass(
            hwnd,
            Some(resize_subclass_proc),
            RESIZE_SUBCLASS_ID,
            state as usize,
        )
    } == 0
    {
        // SAFETY: registration failed, so no subclass owns the raw Rc pointer
        // and this is the only remaining reference to release.
        drop(unsafe { Rc::from_raw(state) });
        return false;
    }
    true
}

#[repr(C)]
struct RgbQuad {
    blue: u8,
    green: u8,
    red: u8,
    reserved: u8,
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    colors_used: u32,
    colors_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [RgbQuad; 2],
}

#[repr(C)]
struct IconInfo {
    is_icon: i32,
    hot_spot_x: u32,
    hot_spot_y: u32,
    mask: *mut c_void,
    color: *mut c_void,
}

struct OwnedBitmap(*mut c_void);

impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the wrapper exclusively owns this GDI bitmap handle.
            let _ = unsafe { DeleteObject(self.0) };
        }
    }
}

fn bitmap_info(width: i32, height: i32, bit_count: u16) -> BitmapInfo {
    BitmapInfo {
        header: BitmapInfoHeader {
            size: u32::try_from(size_of::<BitmapInfoHeader>()).unwrap_or(40),
            width,
            height: -height,
            planes: 1,
            bit_count,
            compression: 0, // BI_RGB
            size_image: 0,
            x_pels_per_meter: 0,
            y_pels_per_meter: 0,
            colors_used: if bit_count == 1 { 2 } else { 0 },
            colors_important: 0,
        },
        colors: [
            RgbQuad {
                blue: 0,
                green: 0,
                red: 0,
                reserved: 0,
            },
            RgbQuad {
                blue: 0xFF,
                green: 0xFF,
                red: 0xFF,
                reserved: 0,
            },
        ],
    }
}

fn write_premultiplied_bgra(rgba: &[u8], target: &mut [u8]) {
    for (source, destination) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(target.as_chunks_mut::<4>().0.iter_mut())
    {
        let alpha = u32::from(source[3]);
        let premultiply =
            |channel: u8| u8::try_from((u32::from(channel) * alpha + 127) / 255).unwrap_or(0);
        destination[0] = premultiply(source[2]);
        destination[1] = premultiply(source[1]);
        destination[2] = premultiply(source[0]);
        destination[3] = source[3];
    }
}

/// Create a Win32 `HICON` that owns copies of its pixels. Windows consumes
/// premultiplied BGRA in a 32-bit alpha icon; the slash and badge renderer
/// produces straight RGBA so the edges need converting once.
fn create_hicon_from_rgba(rgba: &[u8], size: u16) -> Option<*mut c_void> {
    let width = i32::from(size);
    let height = i32::from(size);
    let expected = usize::from(size)
        .checked_mul(usize::from(size))?
        .checked_mul(4)?;
    if width <= 0 || height <= 0 || rgba.len() != expected {
        return None;
    }
    let mut color_info = bitmap_info(width, height, 32);
    let mut color_bits = ptr::null_mut();
    // SAFETY: `color_info` is an initialized BITMAPINFO and `color_bits` is a
    // writable output receiving the pixel storage pointer on success.
    let color_bitmap = unsafe {
        CreateDIBSection(
            ptr::null_mut(),
            &raw mut color_info,
            0, // DIB_RGB_COLORS
            &raw mut color_bits,
            ptr::null_mut(),
            0,
        )
    };
    let _color = OwnedBitmap(color_bitmap);
    if color_bitmap.is_null() || color_bits.is_null() {
        return None;
    }
    // SAFETY: a 32-bit DIB of `width` x `height` exposes `expected` writable
    // bytes at `color_bits` until the owning bitmap is deleted.
    let destination = unsafe { std::slice::from_raw_parts_mut(color_bits.cast::<u8>(), expected) };
    write_premultiplied_bgra(rgba, destination);

    let mut mask_info = bitmap_info(width, height, 1);
    let mut mask_bits = ptr::null_mut();
    // SAFETY: `mask_info` is an initialized 1-bit BITMAPINFO and `mask_bits`
    // is a writable output receiving the mask storage pointer on success.
    let mask_bitmap = unsafe {
        CreateDIBSection(
            ptr::null_mut(),
            &raw mut mask_info,
            0,
            &raw mut mask_bits,
            ptr::null_mut(),
            0,
        )
    };
    let _mask = OwnedBitmap(mask_bitmap);
    if mask_bitmap.is_null() || mask_bits.is_null() {
        return None;
    }
    let mask_stride = (usize::try_from(width).ok()?.checked_add(31)? / 32) * 4;
    let mask_length = mask_stride.checked_mul(usize::try_from(height).ok()?)?;
    // SAFETY: the 1-bit DIB storage is at least `mask_length` writable bytes
    // and remains alive through the owning bitmap.
    unsafe { ptr::write_bytes(mask_bits.cast::<u8>(), 0, mask_length) };
    let mask = unsafe { std::slice::from_raw_parts_mut(mask_bits.cast::<u8>(), mask_length) };
    for row in 0..usize::try_from(height).ok()? {
        for col in 0..usize::try_from(width).ok()? {
            let source = (row * usize::try_from(width).ok()? + col) * 4 + 3;
            if rgba[source] == 0 {
                mask[row * mask_stride + col / 8] |= 0x80 >> (col % 8);
            }
        }
    }

    let icon_info = IconInfo {
        is_icon: 1,
        hot_spot_x: 0,
        hot_spot_y: 0,
        mask: mask_bitmap,
        color: color_bitmap,
    };
    // SAFETY: `icon_info` references live color and mask bitmaps for this call.
    let icon = unsafe { CreateIconIndirect(&raw const icon_info) };
    (!icon.is_null()).then_some(icon)
}

struct RuntimeIconState {
    destroyed: Cell<bool>,
    accent: Cell<AccentPalette>,
    high_contrast: Cell<Option<HighContrastPalette>>,
    dark: Cell<bool>,
    small: Cell<*mut c_void>,
    big: Cell<*mut c_void>,
}

impl RuntimeIconState {
    fn dpi_for_window(hwnd: *mut c_void) -> u32 {
        // SAFETY: `hwnd` is a live window owned by the current thread.
        let measured = unsafe { GetDpiForWindow(hwnd) };
        if measured >= 48 { measured } else { 96 }
    }

    fn icon_extent(dpi: u32, big: bool) -> u16 {
        let metric = if big { SM_CXICON } else { SM_CXSMICON };
        // SAFETY: querying a system metric for a numeric DPI has no pointer preconditions.
        let measured = unsafe { GetSystemMetricsForDpi(metric, dpi) };
        if (1..=512).contains(&measured) {
            return u16::try_from(measured).unwrap_or(if big { 32 } else { 16 });
        }
        let fallback = if big { 32_u16 } else { 16_u16 };
        u16::try_from((i32::from(fallback) * i32::try_from(dpi).unwrap_or(96) + 48) / 96)
            .unwrap_or(fallback)
            .clamp(1, 512)
    }

    fn rebuild(&self, hwnd: *mut c_void, dpi: Option<u32>) -> bool {
        if self.destroyed.get() {
            return false;
        }
        let dpi = dpi
            .filter(|value| *value >= 48)
            .unwrap_or_else(|| Self::dpi_for_window(hwnd));
        let small_size = Self::icon_extent(dpi, false);
        let big_size = Self::icon_extent(dpi, true);
        let small_pixels = crate::icon::render_app_icon_rgba(
            self.accent.get(),
            self.high_contrast.get(),
            self.dark.get(),
            small_size,
        );
        let Some(small) = create_hicon_from_rgba(&small_pixels, small_size) else {
            return false;
        };
        let big_pixels = crate::icon::render_app_icon_rgba(
            self.accent.get(),
            self.high_contrast.get(),
            self.dark.get(),
            big_size,
        );
        let Some(big) = create_hicon_from_rgba(&big_pixels, big_size) else {
            destroy_icon(small);
            return false;
        };

        let previous_small = self.small.replace(small);
        let previous_big = self.big.replace(big);
        // SAFETY: `hwnd` is live and both icons remain owned until replaced below.
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, small as isize);
            if !self.destroyed.get() && self.big.get() == big {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, big as isize);
            }
        }
        destroy_icon(previous_small);
        destroy_icon(previous_big);
        true
    }
}

fn destroy_icon(icon: *mut c_void) {
    if !icon.is_null() {
        // SAFETY: the caller transfers ownership of this live HICON exactly once.
        let _ = unsafe { DestroyIcon(icon) };
    }
}

/// Install or update the real window and taskbar icons with surfaces rendered
/// at the window's physical DPI. Both `ICON_SMALL` and `ICON_BIG` follow the
/// system accent and high-contrast palette.
pub(crate) fn apply_runtime_icon(
    window: &slint::Window,
    accent: AccentPalette,
    high_contrast: Option<HighContrastPalette>,
    dark: bool,
) -> bool {
    let Some(hwnd) = window_hwnd(window) else {
        return false;
    };
    // SAFETY: both calls take a live HWND and return the owning thread id.
    if unsafe { GetWindowThreadProcessId(hwnd, ptr::null_mut()) } != unsafe { GetCurrentThreadId() }
    {
        return false;
    }
    let mut ref_data = 0_usize;
    // SAFETY: `ref_data` is a writable output for the existing subclass check.
    if unsafe {
        GetWindowSubclass(
            hwnd,
            Some(icon_subclass_proc),
            ICON_SUBCLASS_ID,
            &raw mut ref_data,
        )
    } != 0
    {
        if ref_data == 0 {
            return false;
        }
        // WM_SETICON can dispatch nested window messages. Pin our state
        // while sending, even if one of them destroys the HWND.
        let ptr = ref_data as *const RuntimeIconState;
        // SAFETY: `ptr` is the live Rc pointer registered by a previous call;
        // the extra strong reference keeps the state alive across messages.
        let state = unsafe {
            Rc::increment_strong_count(ptr);
            Rc::from_raw(ptr)
        };
        state.accent.set(accent);
        state.high_contrast.set(high_contrast);
        state.dark.set(dark);
        return state.rebuild(hwnd, None);
    }

    let state = Rc::new(RuntimeIconState {
        destroyed: Cell::new(false),
        accent: Cell::new(accent),
        high_contrast: Cell::new(high_contrast),
        dark: Cell::new(dark),
        small: Cell::new(ptr::null_mut()),
        big: Cell::new(ptr::null_mut()),
    });
    let registered = Rc::into_raw(Rc::clone(&state));
    // SAFETY: registers the live `Rc` pointer for this window thread; the
    // subclass owns the strong reference until WM_NCDESTROY releases it.
    if unsafe {
        SetWindowSubclass(
            hwnd,
            Some(icon_subclass_proc),
            ICON_SUBCLASS_ID,
            registered as usize,
        )
    } == 0
    {
        // SAFETY: registration failed, so no subclass owns the raw Rc pointer
        // and this is the only remaining clone to release.
        drop(unsafe { Rc::from_raw(registered) });
        return false;
    }
    state.rebuild(hwnd, None)
}

unsafe extern "system" fn icon_subclass_proc(
    hwnd: *mut c_void,
    msg: u32,
    wparam: usize,
    lparam: isize,
    uid_subclass: usize,
    ref_data: usize,
) -> isize {
    let state_ptr = ref_data as *const RuntimeIconState;
    if state_ptr.is_null() {
        // SAFETY: no subclass state is registered, so forward to the default proc.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }
    // SAFETY: `state_ptr` is the live Rc pointer registered by
    // `apply_runtime_icon`; incrementing keeps the allocation valid across
    // re-entrant messages and `from_raw` adopts that extra reference.
    let state = unsafe {
        Rc::increment_strong_count(state_ptr);
        Rc::from_raw(state_ptr)
    };
    match msg {
        // The backend can clear a window icon during a delayed attribute
        // update. Keep the native pair installed for this subclass's lifetime.
        WM_SETICON if matches!(wparam, ICON_SMALL | ICON_BIG) => {
            let owned = if wparam == ICON_SMALL {
                state.small.get()
            } else {
                state.big.get()
            };
            if !owned.is_null() && lparam != owned as isize {
                return 0;
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_DPICHANGED => {
            let dpi = u32::try_from(wparam & 0xFFFF).unwrap_or(96);
            let _ = state.rebuild(hwnd, Some(dpi));
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_NCDESTROY => {
            if !state.destroyed.replace(true) {
                // SAFETY: the window is being destroyed on its owning thread,
                // so removing the subclass is valid exactly once.
                let _ =
                    unsafe { RemoveWindowSubclass(hwnd, Some(icon_subclass_proc), uid_subclass) };
                destroy_icon(state.small.replace(ptr::null_mut()));
                destroy_icon(state.big.replace(ptr::null_mut()));
                // SAFETY: release the strong reference stored in `ref_data`;
                // `destroyed` guarantees this runs only once.
                drop(unsafe { Rc::from_raw(state_ptr) });
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

/// Restore a minimized secondary window and bring an already-open window to
/// the foreground without creating another instance.
pub(crate) fn bring_window_to_front(window: &slint::Window) -> bool {
    let Some(hwnd) = window_hwnd(window) else {
        return false;
    };
    // SAFETY: `hwnd` belongs to the current thread and is used only for
    // window-state queries and presentation requests.
    let minimized = unsafe { IsIconic(hwnd) } != 0;
    let _ = unsafe { ShowWindow(hwnd, if minimized { 9 } else { 5 }) }; // SW_RESTORE / SW_SHOW
    (unsafe { SetForegroundWindow(hwnd) }) != 0
}

pub(crate) fn set_dark_title_bar(window: &slint::Window, dark: bool) {
    let Some(hwnd) = window_hwnd(window) else {
        return;
    };
    let value = i32::from(dark);
    let mut changed = false;
    for attribute in [20, 19] {
        // SAFETY: `value` is a live i32 whose byte size is passed to the DWM.
        if unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attribute,
                (&raw const value).cast(),
                u32::try_from(size_of::<i32>()).unwrap_or(4),
            )
        } == 0
        {
            changed = true;
            break;
        }
    }
    if changed {
        // Windows 10 needs a non-client frame refresh before the new caption
        // colors are painted after a live light/dark change.
        // SAFETY: `hwnd` is a live window; flags only request a frame refresh.
        unsafe {
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                0,
                0,
                0,
                0,
                0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020,
            ) // NOSIZE | NOMOVE | NOZORDER | NOACTIVATE | FRAMECHANGED
        };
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
    // SAFETY: `corner` is a live i32 whose byte size is passed to the DWM.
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
        // SAFETY: `none` is a live i32 whose byte size is passed to the DWM.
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
    // SAFETY: `requested` is a live i32 whose byte size is passed to the DWM.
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
        // SAFETY: `fallback` is a live i32 whose byte size is passed to the DWM.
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
        // SAFETY: this guard is created only after OpenClipboard succeeded.
        unsafe { CloseClipboard() };
    }
}

struct ClipboardMemory(*mut c_void);

impl Drop for ClipboardMemory {
    fn drop(&mut self) {
        // SAFETY: the allocation is owned until transferred with `mem::forget`.
        unsafe { GlobalFree(self.0) };
    }
}

pub(crate) fn set_clipboard_text(window: &slint::Window, text: &str) -> Result<(), String> {
    let owner =
        window_hwnd(window).ok_or_else(|| std::io::Error::from_raw_os_error(1400).to_string())?;
    let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = data
        .len()
        .checked_mul(2)
        .ok_or_else(|| std::io::Error::from_raw_os_error(8).to_string())?;
    // SAFETY: allocates a movable global block of the checked byte length.
    let handle = unsafe { GlobalAlloc(0x42, bytes) };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let memory = ClipboardMemory(handle);
    // SAFETY: locks the live global block for writing its UTF-16 payload.
    let destination = unsafe { GlobalLock(handle).cast::<u16>() };
    if destination.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: `destination` exposes `data.len()` writable u16 slots while locked.
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), destination, data.len()) };
    // SAFETY: matches the successful GlobalLock above.
    unsafe { GlobalUnlock(handle) };
    // SAFETY: opens the clipboard for the live owner window on this thread.
    if unsafe { OpenClipboard(owner) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let _clipboard = ClipboardGuard;
    // SAFETY: the clipboard is open on this thread.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: transfers the global allocation to the clipboard on success.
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
    fn SetLastError(code: u32);
    fn GetCurrentThreadId() -> u32;
    fn GetUserDefaultUILanguage() -> u16;
    fn GetLocalTime(value: *mut [u16; 8]);
    fn FormatMessageW(
        flags: u32,
        source: *const c_void,
        message_id: u32,
        language_id: u32,
        buffer: *mut u16,
        size: u32,
        arguments: *const *mut c_void,
    ) -> u32;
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
    fn GetDpiForWindow(hwnd: *mut c_void) -> u32;
    fn GetSystemMetricsForDpi(index: i32, dpi: u32) -> i32;
    fn CreateIconIndirect(info: *const IconInfo) -> *mut c_void;
    fn DestroyIcon(icon: *mut c_void) -> i32;
    fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn PostMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
    fn IsIconic(hwnd: *mut c_void) -> i32;
    fn ShowWindow(hwnd: *mut c_void, command: i32) -> i32;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    fn SetWindowPos(
        hwnd: *mut c_void,
        insert_after: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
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

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateDIBSection(
        context: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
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
    fn ShellExecuteExW(info: *mut ShellExecuteInfoW) -> i32;
    fn SHGetKnownFolderPath(
        folder_id: *const Guid,
        flags: u32,
        token: *mut c_void,
        path: *mut *mut u16,
    ) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(memory: *mut c_void);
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
        AccentPalette, client_animations_enabled, contrast_text_rgb, create_hicon_from_rgba,
        destroy_icon, high_contrast_palette, is_color_dark, mono_font_family, relative_luminance,
        rgb_from_colorref, shell_execute_error, system_accent_palette, system_prefers_dark,
        ui_font_family, unpack_size, write_premultiplied_bgra,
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
    fn accent_palette_decodes_registry_binary_and_rejects_invalid_buffers() {
        assert!(AccentPalette::from_registry_bytes(&[0; 27]).is_none());
        assert!(AccentPalette::from_registry_bytes(&[0; 32]).is_none());

        let raw: [u8; 32] = [
            0xFF, 0xD0, 0xE0, 0x00, // light3
            0xF0, 0x90, 0xB8, 0x00, // light2
            0xE0, 0x60, 0x90, 0x00, // light1
            0xC8, 0x30, 0x68, 0x00, // base
            0xA0, 0x20, 0x50, 0x00, // dark1
            0x78, 0x14, 0x3A, 0x00, // dark2
            0x50, 0x0A, 0x26, 0x00, // dark3
            0x00, 0x00, 0x00, 0x00,
        ];
        let palette = AccentPalette::from_registry_bytes(&raw).unwrap();
        assert_eq!(palette.light3, [0xFF, 0xD0, 0xE0]);
        assert_eq!(palette.dark_fill(), [0xF0, 0x90, 0xB8]);
        assert_eq!(palette.base, [0xC8, 0x30, 0x68]);
        assert_eq!(palette.light_fill(), [0xA0, 0x20, 0x50]);
        assert_eq!(palette.light_text(), [0x78, 0x14, 0x3A]);
        assert_eq!(palette.dark3, [0x50, 0x0A, 0x26]);
    }

    #[test]
    fn accent_palette_from_base_rgb_orders_tonal_luminance() {
        let palette = AccentPalette::from_base_rgb([0x10, 0x7C, 0x10]);
        assert_eq!(palette.base, [0x10, 0x7C, 0x10]);
        assert!(relative_luminance(palette.light3) > relative_luminance(palette.light2));
        assert!(relative_luminance(palette.light2) > relative_luminance(palette.base));
        assert!(relative_luminance(palette.base) > relative_luminance(palette.dark2));
    }

    #[test]
    fn contrast_text_rgb_picks_legible_foreground() {
        let blue = AccentPalette::default_blue();
        assert_eq!(contrast_text_rgb(blue.light_fill()), [0xFF, 0xFF, 0xFF]);
        assert_eq!(contrast_text_rgb(blue.dark_fill()), [0x00, 0x00, 0x00]);
        assert_eq!(contrast_text_rgb([0xFF, 0xE0, 0x40]), [0x00, 0x00, 0x00]);
        assert_eq!(contrast_text_rgb([0x28, 0x10, 0x60]), [0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn system_theme_accessibility_and_font_probes_succeed() {
        let _ = system_prefers_dark();
        let _ = system_accent_palette();
        let _ = client_animations_enabled();
        let _ = high_contrast_palette();
        assert!(matches!(ui_font_family(), "Segoe UI Variable" | "Segoe UI"));
        assert!(matches!(mono_font_family(), "Cascadia Mono" | "Consolas"));
    }

    #[test]
    fn shell_execute_failures_report_the_returned_code() {
        let missing_file = shell_execute_error(2, 0);
        assert!(missing_file.contains('2'));
        assert_ne!(missing_file, "");
        let sharing = shell_execute_error(0, 26);
        assert!(sharing.contains("26"));
        assert!(sharing.to_ascii_lowercase().contains("sharing"));
        assert!(!sharing.to_ascii_lowercase().contains("dos"));
        let win32_sharing = shell_execute_error(32, 0);
        let legacy_dll = shell_execute_error(0, 32);
        assert!(win32_sharing.starts_with("32: "));
        assert!(legacy_dll.contains("DLL"));
        assert_ne!(win32_sharing, legacy_dll);
        assert_eq!(shell_execute_error(0, 0), "0");
    }

    #[test]
    fn native_icon_conversion_creates_and_cleans_up_dib_icons() {
        for size in [16_u16, 32, 48] {
            let length = usize::from(size) * usize::from(size) * 4;
            let center = usize::from(size) / 2;
            let mut rgba = vec![0_u8; length];
            let pixel = (center * usize::from(size) + center) * 4;
            rgba[pixel..pixel + 4].copy_from_slice(&[0x20, 0x50, 0x90, 0xFF]);
            let icon = create_hicon_from_rgba(&rgba, size);
            let Some(icon) = icon else {
                panic!("create {size}px HICON");
            };
            destroy_icon(icon);
        }
        assert!(create_hicon_from_rgba(&[0; 3], 16).is_none());
    }

    #[test]
    fn icon_pixels_are_premultiplied_and_stored_in_bgra_order() {
        let mut target = [0_u8; 8];
        write_premultiplied_bgra(&[0x20, 0x50, 0x90, 0x80, 0x40, 0x30, 0x20, 0], &mut target);
        assert_eq!(target, [0x48, 0x28, 0x10, 0x80, 0, 0, 0, 0]);
    }
}
