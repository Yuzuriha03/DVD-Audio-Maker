use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, TryRecvError, channel, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use dvda_core::app::AppOptions;
use raw_window_handle::HasWindowHandle;
use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
use slint::{
    CloseRequestResponse, Color, ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode,
    VecModel, Weak,
};

use crate::{
    AppWindow, LicenseParagraph, LicenseParagraphKind, LicenseWindow, Severity, Theme,
    i18n::{Lang, tr},
    icon,
    logs::{LogExport, LogStore},
    native::{self, AccentPalette, HighContrastPalette},
    profile::{
        DefaultProfileStore, ProfileForm, normalized_profile_path_with_default, profile_language,
        step_field_number, valid_field_number,
    },
    task::{self, TaskFinished, TaskStatus, WorkerEvent, WorkerEventSender},
    updates::{self, DownloadEvent, DownloadOutcome, UpdateCheckError, UpdateDownloadError},
};

include!(concat!(env!("OUT_DIR"), "/licenses.rs"));

const DOCUMENTS: [(&str, &str); 7] = [
    ("LICENSE", PROJECT_LICENSE),
    ("FFMPEG-LICENSE.txt", FFMPEG_LICENSE),
    ("THIRD-PARTY.txt", THIRD_PARTY_ZH),
    ("THIRD-PARTY.en.txt", THIRD_PARTY_EN),
    ("NOTICE-Image.txt", IMAGE_NOTICES),
    ("NOTICE-Menu.txt", MENU_NOTICES),
    ("NOTICE-Desktop.txt", DESKTOP_NOTICES),
];

type SharedState = Rc<RefCell<AppState>>;

/// Values of the Slint `status-kind` property.
const STATUS_RUNNING: i32 = 1;
const LOG_SCROLL_HOLD_DURATION: Duration = Duration::from_secs(10);
const LOG_SCROLL_CHANGE_EPSILON: f32 = 1.0;
const LOG_SCROLL_BOTTOM_TOLERANCE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum LogScrollAction {
    FollowBottom,
    HoldAt(f32),
    KeepCurrent(f32),
}

/// Tracks user-driven scrolling in the log viewport so live updates pause
/// tail-following for 10 seconds while reviewing earlier lines, and resume
/// immediately if the user scrolls back to the bottom.
struct LogScrollTracker {
    last_offset: f32,
    hold_offset: Option<f32>,
    hold_until: Option<Instant>,
    pending_wheel_bottom: Option<f32>,
}

impl LogScrollTracker {
    const fn new() -> Self {
        Self {
            last_offset: 0.0,
            hold_offset: None,
            hold_until: None,
            pending_wheel_bottom: None,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    fn clear_hold(&mut self) {
        self.hold_offset = None;
        self.hold_until = None;
        self.pending_wheel_bottom = None;
    }

    fn is_at_bottom(offset: f32, max_scroll: f32) -> bool {
        max_scroll <= LOG_SCROLL_BOTTOM_TOLERANCE
            || (max_scroll - offset) <= LOG_SCROLL_BOTTOM_TOLERANCE
    }

    fn user_scrolled(&mut self, offset: f32, max_scroll: f32, now: Instant) {
        self.last_offset = offset.clamp(0.0, max_scroll.max(0.0));
        if Self::is_at_bottom(self.last_offset, max_scroll) {
            self.clear_hold();
            // Slint may signal a wheel event before its first animation frame.
            self.pending_wheel_bottom = Some(max_scroll);
        } else {
            self.pending_wheel_bottom = None;
            self.hold_offset = Some(self.last_offset);
            self.hold_until = Some(now + LOG_SCROLL_HOLD_DURATION);
        }
    }

    fn observe(&mut self, offset: f32, max_scroll: f32, now: Instant) {
        // Virtual rows can move during layout. Only sample a delayed wheel
        // movement once, and only if the measured scroll range stayed stable.
        self.last_offset = offset.clamp(0.0, max_scroll.max(0.0));
        let wheel_bottom = self.pending_wheel_bottom.take();
        if Self::is_at_bottom(self.last_offset, max_scroll)
            || self.hold_until.is_some_and(|deadline| now >= deadline)
        {
            self.clear_hold();
        } else if let Some(bottom) = wheel_bottom
            && (bottom - max_scroll).abs() <= LOG_SCROLL_CHANGE_EPSILON
        {
            self.user_scrolled(offset, max_scroll, now);
        }
    }

    fn action_for_update(&mut self, live_log: bool, now: Instant) -> LogScrollAction {
        if let Some(deadline) = self.hold_until {
            if now < deadline {
                if let Some(offset) = self.hold_offset {
                    return LogScrollAction::HoldAt(offset);
                }
            } else {
                self.clear_hold();
            }
        }
        if live_log {
            LogScrollAction::FollowBottom
        } else {
            LogScrollAction::KeepCurrent(self.last_offset)
        }
    }

    fn record_programmatic_offset(&mut self, offset: f32) {
        self.pending_wheel_bottom = None;
        self.last_offset = offset.max(0.0);
    }
}

const fn status_kind(status: TaskStatus) -> i32 {
    match status {
        TaskStatus::Succeeded => 2,
        TaskStatus::Failed => 3,
        TaskStatus::Cancelled => 4,
    }
}
type UpdateResult = Result<Option<(dvda_core::updates::Update, String)>, UpdateCheckError>;

struct UpdateCheck {
    receiver: Receiver<UpdateResult>,
    started: Instant,
    cancel: updates::CancelSignal,
    manual: bool,
}

impl Drop for UpdateCheck {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

struct UpdateDownload {
    receiver: Receiver<DownloadEvent>,
    cancel: updates::CancelSignal,
    version: String,
}

impl Drop for UpdateDownload {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OsVisualEnv {
    system_dark: bool,
    animations_enabled: bool,
    high_contrast: Option<HighContrastPalette>,
    accent: AccentPalette,
}

impl OsVisualEnv {
    fn query() -> Self {
        Self {
            system_dark: native::system_prefers_dark(),
            animations_enabled: native::client_animations_enabled(),
            high_contrast: native::high_contrast_palette(),
            accent: native::system_accent_palette(),
        }
    }

    fn effective_dark(&self, theme_mode: i32) -> bool {
        if let Some(hc) = &self.high_contrast {
            hc.is_dark()
        } else {
            match theme_mode {
                1 => false,
                2 => true,
                _ => self.system_dark,
            }
        }
    }
}

enum DialogAction {
    None,
    Close,
    Recovery(Box<AppOptions>),
    Retention(Box<AppOptions>),
    Download(dvda_core::updates::Update),
    RevealFile(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogOutcome {
    Primary,
    Secondary,
    Dismiss,
}

struct PendingDialog {
    title: String,
    message: String,
    primary: String,
    secondary: Option<String>,
    action: DialogAction,
}

enum ExportJob {
    Waiting { path: PathBuf, snapshot: LogExport },
    Writing(Receiver<Result<(PathBuf, bool), String>>),
}

struct NativeDialogGuard<'a> {
    state: &'a SharedState,
    window: &'a AppWindow,
}

impl<'a> NativeDialogGuard<'a> {
    fn enter(state: &'a SharedState, window: &'a AppWindow) -> Option<Self> {
        {
            let mut state_ref = state.borrow_mut();
            if state_ref.native_dialog_open
                || state_ref.close_when_done
                || !state_ref.pending_dialogs.is_empty()
            {
                return None;
            }
            state_ref.native_dialog_open = true;
        }
        Some(Self { state, window })
    }
}

impl Drop for NativeDialogGuard<'_> {
    fn drop(&mut self) {
        self.state.borrow_mut().native_dialog_open = false;
        service_dialogs(self.state, self.window);
    }
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Busy, cancellation, deferred close, native dialog and manual update state are independent UI flags"
)]
struct AppState {
    lang: Lang,
    language_arg: Option<String>,
    base: Option<AppOptions>,
    default_profile: DefaultProfileStore,
    logs: LogStore,
    log_scroll: LogScrollTracker,
    last_log_revision: Option<u64>,
    pending_log_scroll_sync: Option<LogScrollAction>,
    log_scroll_sync_timer: Timer,
    sender: WorkerEventSender,
    receiver: Receiver<WorkerEvent>,
    busy: bool,
    cancelling: bool,
    cancel: Option<Arc<AtomicBool>>,
    started: Option<Instant>,
    elapsed_seconds: u64,
    status_key: &'static str,
    close_when_done: bool,
    dialog_action: DialogAction,
    pending_dialogs: VecDeque<PendingDialog>,
    native_dialog_open: bool,
    update_check: Option<UpdateCheck>,
    update: Option<(dvda_core::updates::Update, String)>,
    update_download: Option<UpdateDownload>,
    cleanup: Option<Receiver<Result<(), String>>>,
    export: Option<ExportJob>,
    stage_key: &'static str,
    log_deferred: bool,
    toast_timer: Option<Timer>,
    license_window: Option<Weak<LicenseWindow>>,
    os_env: OsVisualEnv,
    applied_dark: Option<bool>,
    applied_icon_key: Option<(AccentPalette, Option<HighContrastPalette>, bool)>,
    poll_timer: Timer,
    poll_fast: bool,
    last_elapsed_shown: Option<u64>,
}

impl AppState {
    fn request_close(&mut self) {
        self.close_when_done = true;
        if let Some(download) = &self.update_download {
            download.cancel.cancel();
        }
    }

    // A task can finish while the user is reading the stop-and-exit prompt.
    // Keep any accepted exit request and unrelated dialogs intact.
    fn expire_close_prompt(&mut self) -> bool {
        self.pending_dialogs
            .retain(|dialog| !matches!(dialog.action, DialogAction::Close));
        if matches!(self.dialog_action, DialogAction::Close) {
            self.dialog_action = DialogAction::None;
            return true;
        }
        false
    }

    fn new(
        lang: Lang,
        language_arg: Option<&str>,
        base: Option<AppOptions>,
        default_profile: DefaultProfileStore,
    ) -> Self {
        let (sender, receiver) = std::sync::mpsc::channel();
        Self {
            lang,
            language_arg: language_arg.map(str::to_owned),
            base,
            default_profile,
            logs: LogStore::new(),
            log_scroll: LogScrollTracker::new(),
            last_log_revision: None,
            pending_log_scroll_sync: None,
            log_scroll_sync_timer: Timer::default(),
            sender: WorkerEventSender::new(sender),
            receiver,
            busy: false,
            cancelling: false,
            cancel: None,
            started: None,
            elapsed_seconds: 0,
            status_key: "ready",
            close_when_done: false,
            dialog_action: DialogAction::None,
            pending_dialogs: VecDeque::new(),
            native_dialog_open: false,
            update_check: None,
            update: None,
            update_download: None,
            cleanup: None,
            export: None,
            stage_key: "",
            log_deferred: false,
            toast_timer: None,
            license_window: None,
            os_env: OsVisualEnv::query(),
            applied_dark: None,
            applied_icon_key: None,
            poll_timer: Timer::default(),
            poll_fast: false,
            last_elapsed_shown: None,
        }
    }
}

pub(crate) fn run(profile: Option<PathBuf>, language: Option<&str>) -> Result<(), String> {
    let default_profile = DefaultProfileStore::discover();
    let options = AppOptions::load_with_default(profile.as_deref(), Some(default_profile.path()))?;
    let selected = profile.or_else(|| options.config_path.clone());
    let lang = language
        .map(Lang::from_code)
        .or_else(|| {
            selected
                .as_deref()
                .and_then(profile_language)
                .map(|code| Lang::from_code(&code))
        })
        .unwrap_or_else(|| {
            if selected.is_some() {
                Lang::from_code(&options.language)
            } else {
                Lang::from_code("auto")
            }
        });
    let mut form = ProfileForm::from_options(&options);
    let invalid_rate = form.audio_issue() == Some("invalid_sample_rate");
    if invalid_rate {
        form.sample_rate_value = 48_000;
    }
    let invalid_bits = form.audio_issue() == Some("invalid_bits");
    if invalid_bits {
        form.bits_value = 24;
    }
    slint::BackendSelector::new()
        .require_d3d()
        .with_winit_window_attributes_hook(|attributes| {
            attributes
                .with_transparent(true)
                .with_no_redirection_bitmap(true)
        })
        .select()
        .map_err(|error| error.to_string())?;
    let window = AppWindow::new().map_err(|error| error.to_string())?;
    updates::cleanup_replaced_executable();
    window.set_ui_font_family(native::ui_font_family().into());
    window.set_mono_font_family(native::mono_font_family().into());
    window.set_version(updates::display_version().as_str().into());
    window.set_language(language_index(lang));
    window.set_status_text(tr(lang, "ready").into());
    window.set_activity_text(tr(lang, "ready_hint").into());
    let state = Rc::new(RefCell::new(AppState::new(
        lang,
        language,
        Some(options),
        default_profile,
    )));
    window.set_log_blocks(ModelRc::from(Rc::clone(&state.borrow().logs.blocks)));
    bind_callbacks(&window, &state);
    form.apply(&window);
    if let Some(path) = selected {
        window.set_profile_path(path.to_string_lossy().as_ref().into());
    }
    sync_visual_environment(&state, &window, false);

    if invalid_rate {
        let reset = phrase(
            lang,
            "已将采样率重置为 48 kHz。",
            "已將取樣率重設為 48 kHz。",
            "The sample rate was reset to 48 kHz.",
            "サンプルレートを 48 kHz に戻しました。",
            "샘플 레이트를 48 kHz로 재설정했습니다.",
        );
        show_error(
            &state,
            &window,
            format!("{} {reset}", tr(lang, "invalid_sample_rate")),
        );
    }
    if invalid_bits {
        show_error(
            &state,
            &window,
            format!("{} {}", tr(lang, "invalid_bits"), tr(lang, "bits_reset")),
        );
    }
    start_update_check(&state, &window, false);
    configure_poll_timer(&state, &window, true);
    window.show().map_err(|error| error.to_string())?;
    window.invoke_sync_color_scheme();
    schedule_native_window_setup(window.as_weak(), 0, visual_callback(&state, &window), {
        let state = Rc::clone(&state);
        move |window| {
            sync_visual_environment(&state, window, true);
        }
    });
    let result = slint::run_event_loop();
    {
        let mut state_ref = state.borrow_mut();
        state_ref.poll_timer.stop();
        state_ref.log_scroll_sync_timer.stop();
        state_ref.update_check = None;
        state_ref.update_download = None;
    }
    autosave(&state, &window);
    state.borrow_mut().logs.flush();
    result.map_err(|error| error.to_string())
}

fn ensure_log_file(logs: &mut LogStore) {
    if let Err(error) = logs.ensure_file() {
        logs.push_status(
            &format!("无法继续保存完整日志。请检查磁盘空间或目录权限。{error}"),
            true,
        );
    }
}

fn configure_poll_timer(state: &SharedState, window: &AppWindow, force: bool) {
    let fast = {
        let state_ref = state.borrow();
        state_ref.busy
            || state_ref.update_check.is_some()
            || state_ref.update_download.is_some()
            || state_ref.cleanup.is_some()
            || state_ref.export.is_some()
    };
    {
        let mut state_ref = state.borrow_mut();
        if !force && state_ref.poll_fast == fast {
            return;
        }
        state_ref.poll_fast = fast;
    }
    let interval = Duration::from_millis(if fast { 100 } else { 1000 });
    let state_weak = Rc::downgrade(state);
    let window_weak = window.as_weak();
    state
        .borrow()
        .poll_timer
        .start(TimerMode::Repeated, interval, move || {
            if let (Some(state), Some(window)) = (state_weak.upgrade(), window_weak.upgrade()) {
                poll(&state, &window);
            }
        });
}

fn rgb_color([r, g, b]: [u8; 3]) -> Color {
    Color::from_rgb_u8(r, g, b)
}

fn rgba_color([r, g, b]: [u8; 3], alpha: u8) -> Color {
    Color::from_argb_u8(alpha, r, g, b)
}

fn apply_theme_globals(theme: &Theme, env: &OsVisualEnv) {
    theme.set_animations_enabled(env.animations_enabled);
    let light_fill = env.accent.light_fill();
    let dark_fill = env.accent.dark_fill();
    theme.set_accent_light_fill(rgb_color(light_fill));
    theme.set_accent_light_hover(rgba_color(light_fill, 0xE6));
    theme.set_accent_light_pressed(rgba_color(light_fill, 0xCC));
    theme.set_accent_light_text(rgb_color(env.accent.light_text()));
    theme.set_accent_light_subtle(rgba_color(light_fill, 0x1A));
    theme.set_accent_on_light(rgb_color(native::contrast_text_rgb(light_fill)));
    theme.set_accent_dark_fill(rgb_color(dark_fill));
    theme.set_accent_dark_hover(rgba_color(dark_fill, 0xE6));
    theme.set_accent_dark_pressed(rgba_color(dark_fill, 0xCC));
    theme.set_accent_dark_text(rgb_color(env.accent.dark_text()));
    theme.set_accent_dark_subtle(rgba_color(dark_fill, 0x26));
    theme.set_accent_on_dark(rgb_color(native::contrast_text_rgb(dark_fill)));
    if let Some(hc) = &env.high_contrast {
        theme.set_high_contrast(true);
        theme.set_hc_window(rgb_color(hc.window));
        theme.set_hc_text(rgb_color(hc.text));
        theme.set_hc_disabled(rgb_color(hc.disabled_text));
        theme.set_hc_highlight(rgb_color(hc.highlight));
        theme.set_hc_highlight_text(rgb_color(hc.highlight_text));
        theme.set_hc_button_face(rgb_color(hc.button_face));
        theme.set_hc_button_text(rgb_color(hc.button_text));
        theme.set_hc_hotlight(rgb_color(hc.hotlight));
    } else {
        theme.set_high_contrast(false);
    }
}

fn sync_visual_environment(state: &SharedState, window: &AppWindow, force_backdrop: bool) {
    sync_visual_environment_with_env(state, window, force_backdrop, OsVisualEnv::query());
}

fn sync_visual_environment_with_env(
    state: &SharedState,
    window: &AppWindow,
    force_backdrop: bool,
    env: OsVisualEnv,
) {
    let dark = env.effective_dark(window.get_theme_mode());
    let high_contrast = env.high_contrast.is_some();
    let icon_key = (env.accent, env.high_contrast, dark);

    let (backdrop_needed, icon_needed, license) = {
        let mut state_ref = state.borrow_mut();
        let hc_changed = state_ref.os_env.high_contrast.is_some() != high_contrast;
        let dark_changed = state_ref.applied_dark != Some(dark);
        let icon_changed = state_ref.applied_icon_key != Some(icon_key);
        state_ref.os_env = env;
        state_ref.applied_dark = Some(dark);
        if icon_changed {
            state_ref.applied_icon_key = Some(icon_key);
        }
        (
            force_backdrop || hc_changed || dark_changed,
            icon_changed,
            state_ref.license_window.as_ref().and_then(Weak::upgrade),
        )
    };

    apply_theme_globals(&window.global::<Theme>(), &env);
    // Only the About page uses Slint's large bitmap. Binding it to Window.icon
    // would let winit replace both DPI-sized Win32 icons on a later redraw.
    if icon_needed {
        window.set_app_icon(icon::render_app_icon(env.accent, env.high_contrast, dark));
    }
    if window.get_dark() != dark {
        window.set_dark(dark);
    }
    window.invoke_sync_color_scheme();
    if icon_needed || force_backdrop {
        native::apply_runtime_icon(window.window(), env.accent, env.high_contrast, dark);
    }
    if backdrop_needed && native::has_window_hwnd(window.window()) {
        let mica = native::apply_system_backdrop(
            window.window(),
            dark,
            high_contrast,
            native::SystemBackdrop::MicaAlt,
        );
        window.set_mica_enabled(mica);
    }

    if let Some(license) = license {
        apply_theme_globals(&license.global::<Theme>(), &env);
        if license.get_dark() != dark {
            license.set_dark(dark);
        }
        license.invoke_sync_color_scheme();
        if icon_needed || force_backdrop {
            native::apply_runtime_icon(license.window(), env.accent, env.high_contrast, dark);
        }
        if backdrop_needed && native::has_window_hwnd(license.window()) {
            let mica = native::apply_system_backdrop(
                license.window(),
                dark,
                high_contrast,
                native::SystemBackdrop::MicaAlt,
            );
            license.set_mica_enabled(mica);
        }
    }
}

fn bind_callbacks(window: &AppWindow, state: &SharedState) {
    window.on_lookup(|key, language| interface_text(lang_from_index(language), &key).into());
    window.on_field_help(|key, language| setting_help(lang_from_index(language), &key).into());
    window.on_valid_number(|value, field| valid_field_number(&value, field));
    window.on_step_number(|value, field, delta| step_field_number(&value, field, delta).into());
    window.on_browse_target({
        let state = Rc::clone(state);
        let window = window.as_weak();
        move |target| {
            if let Some(window) = window.upgrade() {
                browse_target(&state, &window, target.as_str());
            }
        }
    });
    window.on_open_profile(bind(state, window, open_profile));
    window.on_save_profile(bind(state, window, save_profile));
    window.on_save_profile_as(bind(state, window, save_profile_as));
    window.on_start_task(bind(state, window, start_task));
    window.on_cancel_task(bind(state, window, cancel_task));
    window.on_open_output(bind(state, window, open_output));
    window.on_export_log(bind(state, window, export_log));
    crate::log_selection::bind(window);
    window.on_copy_log(bind(state, window, copy_log));
    window.on_copy_log_selection({
        let state = Rc::clone(state);
        let window = window.as_weak();
        move |range| {
            if let Some(window) = window.upgrade()
                && let Some(text) =
                    crate::log_selection::selected_text(&window.get_log_blocks(), &range)
            {
                copy_log_text(&state, &window, &text);
            }
        }
    });
    window.on_clear_log(bind(state, window, clear_log));
    window.on_jump_log_bottom(bind(state, window, |state, window| {
        window.set_live_log(true);
        refresh_logs_from_toolbar(state, window);
    }));
    window.on_refresh_logs(bind(state, window, refresh_logs_from_toolbar));
    window.on_log_scrolled(bind(state, window, handle_log_scrolled));
    window.on_language_changed({
        let state = Rc::clone(state);
        let window = window.as_weak();
        move |index| {
            if let Some(window) = window.upgrade() {
                window.set_language(index);
                change_language(&state, &window);
            }
        }
    });
    bind_native_theme(window, state);
    window.on_open_licenses(bind(state, window, open_license_window));
    window.on_notify({
        let state = Rc::clone(state);
        let window = window.as_weak();
        move |message| {
            if let Some(window) = window.upgrade() {
                notify_text(&state, &window, message.to_string(), Severity::Success);
            }
        }
    });
    window.on_check_updates(bind(state, window, |state, window| {
        start_update_check(state, window, true);
    }));
    window.on_cancel_update_download({
        let state = Rc::clone(state);
        move || {
            if let Some(download) = state.borrow().update_download.as_ref() {
                download.cancel.cancel();
            }
        }
    });
    window.on_open_project(bind(state, window, |state, window| {
        let url = tr(state.borrow().lang, "project_url");
        if let Err(error) = native::open_url(url) {
            report_error(state, window, "open_failed", &error);
        }
    }));
    window.on_download_update(bind(state, window, show_update));
    window.on_dialog_primary(bind(state, window, |state, window| {
        resolve_dialog(state, window, DialogOutcome::Primary);
    }));
    window.on_dialog_secondary(bind(state, window, |state, window| {
        resolve_dialog(state, window, DialogOutcome::Secondary);
    }));
    window.on_dialog_dismiss(bind(state, window, |state, window| {
        resolve_dialog(state, window, DialogOutcome::Dismiss);
    }));
    bind_close_handler(window, state);
}

fn bind_close_handler(window: &AppWindow, state: &SharedState) {
    window.window().on_close_requested({
        let state = Rc::clone(state);
        let window = window.as_weak();
        move || {
            let Some(window) = window.upgrade() else {
                return CloseRequestResponse::HideWindow;
            };
            let busy = {
                let mut data = state.borrow_mut();
                if data.native_dialog_open
                    || window.get_dialog_open()
                    || !data.pending_dialogs.is_empty()
                    || data.cleanup.is_some()
                    || data.export.is_some()
                    || data.close_when_done
                {
                    return CloseRequestResponse::KeepWindowShown;
                }
                if !data.busy && data.update_download.is_some() {
                    data.request_close();
                    return CloseRequestResponse::KeepWindowShown;
                }
                data.busy
            };
            if busy {
                if state.borrow().cancelling {
                    state.borrow_mut().request_close();
                } else {
                    show_close_confirmation(&state, &window);
                }
                CloseRequestResponse::KeepWindowShown
            } else {
                let license = state
                    .borrow()
                    .license_window
                    .as_ref()
                    .and_then(Weak::upgrade);
                if let Some(license) = license {
                    let _ = license.hide();
                }
                CloseRequestResponse::HideWindow
            }
        }
    });
}

fn bind_native_theme(window: &AppWindow, state: &SharedState) {
    window.on_theme_mode_changed({
        let window = window.as_weak();
        let state = Rc::clone(state);
        move |mode| {
            if let Some(window) = window.upgrade() {
                window.set_theme_mode(mode);
                sync_visual_environment(&state, &window, false);
                autosave(&state, &window);
            }
        }
    });
}

fn bind(
    state: &SharedState,
    window: &AppWindow,
    callback: impl Fn(&SharedState, &AppWindow) + 'static,
) -> impl Fn() + 'static {
    let state = Rc::clone(state);
    let window = window.as_weak();
    move || {
        if let Some(window) = window.upgrade() {
            callback(&state, &window);
        }
    }
}

fn browse_target(state: &SharedState, window: &AppWindow, target: &str) {
    if window.get_busy() || window.get_dialog_open() {
        return;
    }
    let current = match target {
        "source" => window.get_source(),
        "final" => window.get_final_dir(),
        "work" => window.get_work_dir(),
        "import" => window.get_import_folder(),
        "font-sc" => window.get_font_sc(),
        "font-jp" => window.get_font_jp(),
        "font-kr" => window.get_font_kr(),
        _ => return,
    };
    let path = {
        let Some(_guard) = NativeDialogGuard::enter(state, window) else {
            return;
        };
        let lang = state.borrow().lang;
        let dialog = file_dialog_at(window, &current).set_title(tr(lang, "browse"));
        if target.starts_with("font-") {
            dialog
                .add_filter(tr(lang, "font_filter"), &["ttf", "otf", "ttc"])
                .pick_file()
        } else {
            dialog.pick_folder()
        }
    };
    let Some(path) = path else {
        return;
    };
    if window.get_busy() || window.get_dialog_open() {
        return;
    }
    let value = SharedString::from(path.to_string_lossy().as_ref());
    match target {
        "source" => window.set_source(value),
        "final" => window.set_final_dir(value),
        "work" => window.set_work_dir(value),
        "import" => window.set_import_folder(value),
        "font-sc" => window.set_font_sc(value),
        "font-jp" => window.set_font_jp(value),
        "font-kr" => window.set_font_kr(value),
        _ => {}
    }
}

fn open_profile(state: &SharedState, window: &AppWindow) {
    if window.get_busy() || window.get_dialog_open() {
        return;
    }
    let path = {
        let Some(_guard) = NativeDialogGuard::enter(state, window) else {
            return;
        };
        let current = window.get_profile_path().to_string();
        let lang = state.borrow().lang;
        file_dialog_at(window, &current)
            .add_filter(tr(lang, "json_filter"), &["json"])
            .pick_file()
    };
    let Some(path) = path else {
        return;
    };
    if window.get_busy() || window.get_dialog_open() {
        return;
    }
    match AppOptions::load(Some(&path)) {
        Ok(options) => {
            let form = ProfileForm::from_options(&options);
            if let Some(issue) = form.audio_issue() {
                let lang = state.borrow().lang;
                show_error(state, window, tr(lang, issue).into());
                return;
            }
            form.apply(window);
            sync_visual_environment(state, window, false);
            window.set_profile_path(path.to_string_lossy().as_ref().into());
            if let Some(code) = profile_language(&path) {
                let lang = Lang::from_code(&code);
                window.set_language(language_index(lang));
            }
            state.borrow_mut().base = Some(options);
            apply_language(state, window);
            let lang = state.borrow().lang;
            state
                .borrow_mut()
                .logs
                .push_status(tr(lang, "loaded"), false);
            refresh_logs(state, window);
            autosave(state, window);
        }
        Err(error) => {
            let lang = state.borrow().lang;
            show_error(
                state,
                window,
                format!("{}{error}", tr(lang, "profile_error")),
            );
        }
    }
}

fn current_profile_path(state: &SharedState, window: &AppWindow) -> PathBuf {
    let value = window.get_profile_path();
    normalized_profile_path_with_default(&value, state.borrow().default_profile.path())
}

fn save_profile(state: &SharedState, window: &AppWindow) {
    let path = current_profile_path(state, window);
    let is_default = path == state.borrow().default_profile.path();
    save_profile_to(state, window, &path, is_default);
}

fn save_profile_as(state: &SharedState, window: &AppWindow) {
    if window.get_busy() || window.get_dialog_open() {
        return;
    }
    let path = {
        let Some(_guard) = NativeDialogGuard::enter(state, window) else {
            return;
        };
        let current = current_profile_path(state, window);
        let lang = state.borrow().lang;
        file_dialog_at(window, &current.to_string_lossy())
            .set_file_name(
                current
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .as_ref(),
            )
            .add_filter(tr(lang, "json_filter"), &["json"])
            .save_file()
    };
    let Some(mut path) = path else {
        return;
    };
    if window.get_busy() || window.get_dialog_open() {
        return;
    }
    if path.extension().is_none() {
        path.set_extension("json");
    }
    save_profile_to(state, window, &path, false);
}

fn save_profile_to(state: &SharedState, window: &AppWindow, path: &Path, allow_fallback: bool) {
    if window.get_busy() || window.get_dialog_open() || state.borrow().native_dialog_open {
        return;
    }
    let lang = state.borrow().lang;
    let form = ProfileForm::from_window(window);
    if let Err(error) = form.validate(lang, false) {
        show_error(state, window, error);
        return;
    }
    let base = state.borrow().base.clone();
    let save = |dest: &Path| form.save_checked(dest, base.as_ref(), lang);
    let saved = if allow_fallback {
        state.borrow_mut().default_profile.save(save)
    } else {
        save(path)
            .map(|()| path.to_owned())
            .map_err(dvda_core::app::ProfileSaveError::into_message)
    };
    match saved {
        Ok(path) => {
            window.set_profile_path(path.to_string_lossy().as_ref().into());
            state.borrow_mut().base = AppOptions::load(Some(&path)).ok().or(base);
            state
                .borrow_mut()
                .logs
                .push_status(&format!("{}{}", tr(lang, "saved"), path.display()), false);
            refresh_logs(state, window);
            if path != state.borrow().default_profile.path() {
                autosave(state, window);
            }
        }
        Err(error) => report_error(state, window, "profile_save_failed", &error),
    }
}

fn autosave(state: &SharedState, window: &AppWindow) {
    let lang = state.borrow().lang;
    let base = state.borrow().base.clone();
    let form = ProfileForm::from_window(window);
    let current = current_profile_path(state, window);
    let using_default = current == state.borrow().default_profile.path();
    let saved = state
        .borrow_mut()
        .default_profile
        .save(|path| form.autosave_checked(path, base.as_ref(), lang));
    match saved {
        Ok(path) if using_default && path != current => {
            window.set_profile_path(path.to_string_lossy().as_ref().into());
        }
        Ok(_) => {}
        Err(error) => state.borrow_mut().logs.push_status(
            &format!("{}: {error}", tr(lang, "profile_save_failed")),
            true,
        ),
    }
}

fn change_language(state: &SharedState, window: &AppWindow) {
    apply_language(state, window);
    autosave(state, window);
}

fn apply_language(state: &SharedState, window: &AppWindow) {
    let lang = lang_from_index(window.get_language());
    state.borrow_mut().lang = lang;
    let (busy, status_key, stage_key) = {
        let data = state.borrow();
        (data.busy, data.status_key, data.stage_key)
    };
    let key = if window.get_cleaning() {
        "cleaning"
    } else if window.get_cancelling() {
        "stopping"
    } else {
        status_key
    };
    window.set_status_text(tr(lang, key).into());
    if busy {
        window.set_stage_text(tr(lang, stage_key).into());
        state.borrow_mut().last_elapsed_shown = None;
        update_elapsed(state, window);
    }
    let activity = state.borrow().logs.activity_text(lang);
    if activity.is_empty() {
        window.set_activity_text(tr(lang, "ready_hint").into());
    } else {
        window.set_activity_text(activity.into());
    }
    let license = state
        .borrow()
        .license_window
        .as_ref()
        .and_then(Weak::upgrade);
    if let Some(license) = license {
        license.set_language(language_index(lang));
    }
    refresh_logs_from_toolbar(state, window);
}

fn open_license_window(state: &SharedState, main: &AppWindow) {
    let existing = state
        .borrow()
        .license_window
        .as_ref()
        .and_then(Weak::upgrade);
    if let Some(existing) = existing {
        if let Err(error) = existing.show() {
            show_error(state, main, error.to_string());
        } else {
            native::bring_window_to_front(existing.window());
        }
        return;
    }

    let window = match LicenseWindow::new() {
        Ok(window) => window,
        Err(error) => {
            show_error(state, main, error.to_string());
            return;
        }
    };
    let (lang, env) = {
        let data = state.borrow();
        (data.lang, data.os_env)
    };
    window.set_ui_font_family(native::ui_font_family().into());
    window.set_language(language_index(lang));
    apply_theme_globals(&window.global::<Theme>(), &env);
    window.set_dark(main.get_dark());
    window.invoke_sync_color_scheme();
    bind_license_documents(&window);
    if let Err(error) = window.show() {
        show_error(state, main, error.to_string());
        return;
    }
    state.borrow_mut().license_window = Some(window.as_weak());
    schedule_native_window_setup(window.as_weak(), 0, visual_callback(state, main), {
        let state = Rc::clone(state);
        move |license| {
            let env = state.borrow().os_env;
            native::apply_runtime_icon(
                license.window(),
                env.accent,
                env.high_contrast,
                license.get_dark(),
            );
            let enabled = native::apply_system_backdrop(
                license.window(),
                license.get_dark(),
                env.high_contrast.is_some(),
                native::SystemBackdrop::MicaAlt,
            );
            license.set_mica_enabled(enabled);
        }
    });
}

fn bind_license_documents(window: &LicenseWindow) {
    let names = Rc::new(VecModel::from(
        DOCUMENTS
            .iter()
            .map(|(name, _)| SharedString::from(name.strip_suffix(".txt").unwrap_or(name)))
            .collect::<Vec<_>>(),
    ));
    window.set_license_names(ModelRc::from(names));
    window.set_license_paragraphs(license_model(DOCUMENTS[0].1));
    window.on_lookup(|key, language| interface_text(lang_from_index(language), &key).into());
    window.on_copy_license({
        let weak = window.as_weak();
        move || {
            let Some(license) = weak.upgrade() else {
                return;
            };
            let Ok(index) = usize::try_from(license.get_license_index()) else {
                return;
            };
            if let Some(&(_, text)) = DOCUMENTS.get(index) {
                let lang = lang_from_index(license.get_language());
                match native::set_clipboard_text(license.window(), text) {
                    Ok(()) => license.invoke_copy_feedback(
                        phrase(
                            lang,
                            "文档已复制",
                            "文件已複製",
                            "Document copied",
                            "文書をコピーしました",
                            "문서를 복사했습니다",
                        )
                        .into(),
                        false,
                    ),
                    Err(error) => license.invoke_copy_feedback(
                        format!("{}: {error}", tr(lang, "clipboard_failed")).into(),
                        true,
                    ),
                }
            }
        }
    });
    window.on_select_license({
        let window = window.as_weak();
        move |index| {
            let Ok(index) = usize::try_from(index) else {
                return;
            };
            let Some(&(_, document)) = DOCUMENTS.get(index) else {
                return;
            };
            if let Some(window) = window.upgrade() {
                window.set_license_index(i32::try_from(index).unwrap_or(0));
                window.set_license_paragraphs(license_model(document));
            }
        }
    });
}

fn visual_callback(state: &SharedState, main: &AppWindow) -> Box<dyn Fn()> {
    let state = Rc::downgrade(state);
    let main = main.as_weak();
    Box::new(move || {
        if let (Some(state), Some(main)) = (state.upgrade(), main.upgrade())
            && state.try_borrow_mut().is_ok()
        {
            poll_os_visual_environment(&state, &main);
        }
    })
}

fn schedule_native_window_setup<T: ComponentHandle + 'static>(
    window: Weak<T>,
    attempt: u8,
    visual_changed: Box<dyn Fn()>,
    apply_backdrop: impl Fn(&T) + 'static,
) {
    let Some(strong) = window.upgrade() else {
        return;
    };
    if !native::has_window_hwnd(strong.window()) {
        if attempt < 30 {
            let retry = if attempt == 0 {
                Duration::ZERO
            } else {
                Duration::from_millis(16)
            };
            Timer::single_shot(retry, move || {
                schedule_native_window_setup(window, attempt + 1, visual_changed, apply_backdrop);
            });
        }
        return;
    }
    let weak = strong.as_weak();
    native::install_smooth_resize(
        strong.window(),
        Box::new(move || {
            slint::platform::update_timers_and_animations();
            weak.upgrade()
                .is_some_and(|handle| handle.window().has_active_animations())
        }),
        visual_changed,
    );
    apply_backdrop(&strong);
}

fn license_model(text: &str) -> ModelRc<LicenseParagraph> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut blocks = Vec::new();
    let mut current = String::new();
    for line in normalized.lines() {
        let line = line.trim();
        if line.is_empty() {
            if !current.is_empty() {
                blocks.push(std::mem::take(&mut current));
            }
        } else {
            let is_version_subtitle =
                line.starts_with("Version ") && current.contains("GENERAL PUBLIC LICENSE");
            if !current.is_empty() && (is_version_subtitle || is_section_heading(&current)) {
                blocks.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(line);
        }
    }
    if !current.is_empty() {
        blocks.push(current);
    }
    let paragraphs = blocks
        .into_iter()
        .enumerate()
        .map(|(index, text)| LicenseParagraph {
            kind: paragraph_kind(index, &text),
            text: text.into(),
        })
        .collect::<Vec<_>>();
    ModelRc::from(Rc::new(VecModel::from(paragraphs)))
}

fn is_section_heading(text: &str) -> bool {
    let is_chinese_heading = text.chars().next().is_some_and(|first| {
        matches!(
            first,
            '一' | '二' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十'
        )
    }) && text.chars().nth(1) == Some('、');
    let is_numbered_heading = text.len() < 160
        && text.split_once(". ").is_some_and(|(number, _)| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        });
    is_chinese_heading
        || is_numbered_heading
        || matches!(
            text,
            "Preamble" | "TERMS AND CONDITIONS" | "END OF TERMS AND CONDITIONS"
        )
}

fn paragraph_kind(index: usize, text: &str) -> LicenseParagraphKind {
    if index == 0 && text.contains("GENERAL PUBLIC LICENSE") {
        return LicenseParagraphKind::Title;
    }
    if text == "Version 3, 29 June 2007" {
        return LicenseParagraphKind::Subtitle;
    }
    if text.starts_with("Copyright") || text.starts_with("---") {
        return LicenseParagraphKind::Small;
    }
    let letters = text
        .chars()
        .filter(|character| character.is_alphabetic())
        .count();
    let uppercase = text
        .chars()
        .filter(|character| character.is_uppercase())
        .count();
    let is_short_heading = letters > 0 && letters == uppercase && text.len() < 120;
    if is_section_heading(text) || is_short_heading || index == 0 {
        LicenseParagraphKind::Heading
    } else {
        LicenseParagraphKind::Body
    }
}

fn start_task(state: &SharedState, window: &AppWindow) {
    if window.get_busy()
        || window.get_dialog_open()
        || state.borrow().native_dialog_open
        || !state.borrow().pending_dialogs.is_empty()
        || state.borrow().close_when_done
    {
        return;
    }
    let lang = state.borrow().lang;
    let form = ProfileForm::from_window(window);
    if let Err(error) = form.validate(lang, true) {
        show_error(state, window, error);
        return;
    }
    let path = current_profile_path(state, window);
    let result = form.options(&path, state.borrow().default_profile.path(), lang);
    let (base, options) = match result {
        Ok(options) => options,
        Err(error) => {
            show_error(
                state,
                window,
                format!("{}{error}", tr(lang, "profile_error")),
            );
            return;
        }
    };
    state.borrow_mut().base = Some(base);
    if options.has_unfinished_task() {
        let title = phrase(
            lang,
            "发现未完成的制作",
            "發現未完成的製作",
            "Unfinished production found",
            "未完了の制作が見つかりました",
            "완료되지 않은 제작 발견",
        );
        let message = phrase(
            lang,
            "继续制作会校验并使用已保存的进度；重新制作会删除此任务的中间文件，从头开始。已输出的 ISO 不受影响。",
            "繼續製作會校驗並使用已保存的進度；重新製作會刪除此任務的中間檔案並從頭開始。已輸出的 ISO 不受影響。",
            "Continue to validate and reuse saved progress, or restart to delete intermediate files for this task. Published ISO files are not affected.",
            "保存された進行状況を検証して続行するか、中間ファイルを削除して最初から作成するかを選択してください。出力済み ISO には影響しません。",
            "저장된 진행 상태를 확인하고 이어서 제작하거나, 중간 파일을 삭제하고 처음부터 시작할 수 있습니다. 출력된 ISO는 영향을 받지 않습니다.",
        );
        show_dialog(
            state,
            window,
            title,
            message,
            phrase(lang, "继续制作", "繼續製作", "Continue", "続行", "계속"),
            Some(phrase(
                lang,
                "重新制作",
                "重新製作",
                "Restart",
                "最初から",
                "다시 시작",
            )),
            DialogAction::Recovery(Box::new(options)),
        );
        return;
    }
    launch_task(state, window, options, None);
}

fn launch_task(
    state: &SharedState,
    window: &AppWindow,
    options: AppOptions,
    restart: Option<bool>,
) {
    autosave(state, window);
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut state_ref = state.borrow_mut();
        state_ref.busy = true;
        state_ref.cancelling = false;
        state_ref.cancel = Some(Arc::clone(&cancel));
        state_ref.started = Some(Instant::now());
        state_ref.elapsed_seconds = 0;
        state_ref.last_elapsed_shown = None;
        state_ref.status_key = "started_build";
        state_ref.stage_key = "stage_prepare";
        state_ref.log_deferred = false;
        state_ref.close_when_done = false;
        state_ref.logs.clear();
        state_ref.log_scroll.reset();
        state_ref.last_log_revision = None;
        state_ref.pending_log_scroll_sync = None;
        state_ref.log_scroll_sync_timer.stop();
        ensure_log_file(&mut state_ref.logs);
        let lang = state_ref.lang;
        state_ref.logs.push_status(tr(lang, "started_build"), false);
    }
    let lang = state.borrow().lang;
    configure_poll_timer(state, window, false);
    window.set_busy(true);
    window.set_cancelling(false);
    window.set_status_kind(STATUS_RUNNING);
    window.set_elapsed_text(format_elapsed(0).into());
    window.set_stage_text(tr(lang, "stage_prepare").into());
    window.set_eta_text("".into());
    window.set_log_autoscroll_paused(false);
    window.invoke_clear_log_selection();
    window.set_log_query("".into());
    window.set_log_notice("".into());
    window.set_progress(0);
    window.set_status_text(tr(lang, "started_build").into());
    window.set_activity_text(tr(lang, "started_build").into());
    window.set_active_page(3);
    refresh_logs(state, window);
    let sender = state.borrow().sender.clone();
    let writer = state.borrow().logs.writer.clone();
    if let Err(error) = task::spawn(options, sender, cancel, lang, restart, writer) {
        finish_task(
            state,
            window,
            TaskFinished {
                status: TaskStatus::Failed,
                text: error,
                retained: None,
            },
        );
    }
}

fn cancel_task(state: &SharedState, window: &AppWindow) {
    let cancel = state.borrow().cancel.clone();
    if let Some(cancel) = cancel {
        if cancel.swap(true, Ordering::Relaxed) {
            return;
        }
        state.borrow_mut().cancelling = true;
        window.set_cancelling(true);
        let lang = state.borrow().lang;
        window.set_status_text(tr(lang, "stopping").into());
        window.set_stage_text("".into());
        window.set_eta_text("".into());
        state
            .borrow_mut()
            .logs
            .push_status(tr(lang, "stopping"), false);
        refresh_logs(state, window);
    }
}

fn finish_task(state: &SharedState, window: &AppWindow, finished: TaskFinished) {
    let lang = state.borrow().lang;
    let close_prompt = {
        let mut state_ref = state.borrow_mut();
        state_ref.busy = false;
        state_ref.cancelling = false;
        state_ref.cancel = None;
        state_ref.elapsed_seconds = state_ref
            .started
            .map_or(0, |started| started.elapsed().as_secs());
        state_ref.started = None;
        state_ref.status_key = match finished.status {
            TaskStatus::Succeeded => "done",
            TaskStatus::Cancelled => "cancelled",
            TaskStatus::Failed => "failed",
        };
        let failed = finished.status == TaskStatus::Failed;
        state_ref.logs.push_status(&finished.text, failed);
        if failed {
            let advice = error_advice(lang, &finished.text);
            state_ref.logs.push_status(advice, false);
        }
        state_ref.logs.flush();
        state_ref.expire_close_prompt()
    };
    if close_prompt {
        window.set_dialog_open(false);
    }
    configure_poll_timer(state, window, false);
    window.set_busy(false);
    window.set_cancelling(false);
    window.set_status_kind(status_kind(finished.status));
    window.set_stage_text("".into());
    window.set_eta_text("".into());
    if finished.status == TaskStatus::Succeeded {
        window.set_progress(100);
    }
    let key = state.borrow().status_key;
    window.set_status_text(tr(lang, key).into());
    let activity = state.borrow().logs.activity_text(lang);
    window.set_activity_text(if activity.is_empty() {
        finished.text.into()
    } else {
        activity.into()
    });
    refresh_logs(state, window);
    autosave(state, window);
    if let Some((options, error)) = finished.retained {
        show_retention(
            state,
            window,
            options,
            finished.status == TaskStatus::Cancelled,
            &error,
        );
    }
    service_dialogs(state, window);
}

fn poll(state: &SharedState, window: &AppWindow) {
    observe_log_scroll(state, window);
    poll_background(state, window);
    if state.borrow().busy {
        poll_task(state, window);
    }
    if state.borrow().update_check.is_some() {
        poll_update(state, window);
    }
    if state.borrow().update_download.is_some() {
        poll_update_download(state, window);
    }
    let (log_deferred, hold_active) = {
        let state_ref = state.borrow();
        (
            state_ref.log_deferred,
            state_ref.log_scroll.hold_until.is_some(),
        )
    };
    if window.get_active_page() == 3
        && log_deferred
        && !hold_active
        && !window.invoke_log_selection_active()
    {
        refresh_logs(state, window);
        if window.get_live_log() {
            apply_log_scroll_action(state, window, LogScrollAction::FollowBottom);
        }
    }
    let file_error = state.borrow().logs.take_file_error();
    if let Some(notice) = file_error {
        let activity = {
            let mut state_ref = state.borrow_mut();
            let lang = state_ref.lang;
            state_ref.logs.push_status(&notice, true);
            state_ref.logs.activity_text(lang)
        };
        refresh_logs(state, window);
        window.set_activity_text(activity.into());
    }
    service_dialogs(state, window);
    poll_os_visual_environment(state, window);
}

fn poll_task(state: &SharedState, window: &AppWindow) {
    let mut finish = None;
    let started = Instant::now();
    let mut processed = 0;
    let mut log_changed = false;
    while processed < 1024 && started.elapsed() < Duration::from_millis(10) {
        let event = state.borrow().receiver.try_recv();
        let Ok(event) = event else {
            break;
        };
        processed += 1;
        match event {
            WorkerEvent::Log(batch) => {
                let mut state_ref = state.borrow_mut();
                state_ref.logs.extend(batch);
                log_changed = true;
            }
            WorkerEvent::Status(text, problem) => {
                state.borrow_mut().logs.push_status(&text, problem);
                log_changed = true;
                if problem {
                    let lang = state.borrow().lang;
                    show_dialog(
                        state,
                        window,
                        tr(lang, "dialog_warning_title").into(),
                        text,
                        tr(lang, "dialog_ok").into(),
                        None,
                        DialogAction::None,
                    );
                }
            }
            WorkerEvent::Stage(key) => {
                let lang = {
                    let mut state_ref = state.borrow_mut();
                    state_ref.stage_key = key;
                    state_ref.lang
                };
                if !window.get_cancelling() {
                    window.set_stage_text(tr(lang, key).into());
                }
            }
            WorkerEvent::Finished(finished) => {
                finish = Some(finished);
                break;
            }
        }
    }
    let progress = state.borrow().sender.take_progress();
    if let Ok(value) = progress {
        let value = i32::from(value);
        if value > window.get_progress() {
            window.set_progress(value);
        }
        if window.get_busy() && !window.get_cancelling() {
            let lang = state.borrow().lang;
            window.set_status_text(
                format!("{} · {}%", tr(lang, "started_build"), window.get_progress()).into(),
            );
        }
    }
    if log_changed {
        if window.get_live_log() {
            refresh_logs(state, window);
        } else {
            refresh_log_status(state, window);
        }
    }
    if let Some(finished) = finish {
        finish_task(state, window, finished);
    }
    update_elapsed(state, window);
}

fn poll_os_visual_environment(state: &SharedState, window: &AppWindow) {
    if native::take_visual_env_dirty() {
        let env = OsVisualEnv::query();
        if env != state.borrow().os_env {
            sync_visual_environment_with_env(state, window, false, env);
        }
    }
}

fn handle_log_scrolled(state: &SharedState, window: &AppWindow) {
    {
        let mut state_ref = state.borrow_mut();
        state_ref.pending_log_scroll_sync = None;
        state_ref.log_scroll_sync_timer.stop();
    }
    if !window.get_live_log() {
        return;
    }
    let offset = window.invoke_log_scroll_offset();
    let max_scroll = window.invoke_log_max_scroll();
    state
        .borrow_mut()
        .log_scroll
        .user_scrolled(offset, max_scroll, Instant::now());
    sync_log_pause(state, window);
}

fn observe_log_scroll(state: &SharedState, window: &AppWindow) {
    if !window.get_live_log()
        || window.get_active_page() != 3
        || window.get_log_blocks().row_count() == 0
        || state.borrow().pending_log_scroll_sync.is_some()
    {
        return;
    }
    let needs_position = {
        let data = state.borrow();
        data.log_scroll.hold_until.is_some() || data.log_scroll.pending_wheel_bottom.is_some()
    };
    if needs_position {
        let current = window.invoke_log_scroll_offset();
        let max_scroll = window.invoke_log_max_scroll();
        state
            .borrow_mut()
            .log_scroll
            .observe(current, max_scroll, Instant::now());
    }
    sync_log_pause(state, window);
}

fn sync_log_pause(state: &SharedState, window: &AppWindow) {
    let hold_active = state.borrow().log_scroll.hold_until.is_some();
    let paused = hold_active || window.invoke_log_selection_active();
    if paused != window.get_log_autoscroll_paused() {
        window.set_log_autoscroll_paused(paused);
        if !paused && window.get_live_log() {
            state.borrow_mut().log_deferred = true;
        }
    }
}

fn apply_log_scroll_action(state: &SharedState, window: &AppWindow, action: LogScrollAction) {
    match action {
        LogScrollAction::FollowBottom => {
            window.invoke_scroll_log_to_bottom();
        }
        LogScrollAction::HoldAt(offset) | LogScrollAction::KeepCurrent(offset) => {
            window.invoke_set_log_scroll_offset(offset);
        }
    }
    let updated_offset = window.invoke_log_scroll_offset();
    state
        .borrow_mut()
        .log_scroll
        .record_programmatic_offset(updated_offset);
}

/// Re-asserts the intended scroll offset on the next event-loop turn after
/// Slint's delayed `TextInput` `ChangeTracker` runs, so a focused read-only
/// caret cannot snap the `ScrollView` back to the top when new logs arrive.
fn schedule_log_scroll_resync(state: &SharedState, window: &AppWindow, action: LogScrollAction) {
    let state_weak = Rc::downgrade(state);
    let window_weak = window.as_weak();
    let mut state_ref = state.borrow_mut();
    state_ref.pending_log_scroll_sync = Some(action);
    state_ref
        .log_scroll_sync_timer
        .start(TimerMode::SingleShot, Duration::ZERO, move || {
            let (Some(state), Some(window)) = (state_weak.upgrade(), window_weak.upgrade()) else {
                return;
            };
            let pending = state.borrow_mut().pending_log_scroll_sync.take();
            if let Some(action) = pending {
                apply_log_scroll_action(&state, &window, action);
            }
        });
}

fn refresh_logs(state: &SharedState, window: &AppWindow) {
    refresh_logs_inner(state, window, false);
}

fn refresh_logs_from_toolbar(state: &SharedState, window: &AppWindow) {
    window.invoke_clear_log_selection();
    {
        let mut state_ref = state.borrow_mut();
        state_ref.log_scroll.clear_hold();
        state_ref.pending_log_scroll_sync = None;
        state_ref.log_scroll_sync_timer.stop();
    }
    window.set_log_autoscroll_paused(false);
    refresh_logs_inner(state, window, true);
}

fn clear_log(state: &SharedState, window: &AppWindow) {
    if window.get_dialog_open() {
        return;
    }
    {
        let mut data = state.borrow_mut();
        data.logs.clear_view();
        data.last_log_revision = None;
    }
    window.set_log_query("".into());
    refresh_logs_from_toolbar(state, window);
}

fn refresh_log_status(state: &SharedState, window: &AppWindow) {
    let (problems, activity, elapsed) = {
        let data = state.borrow();
        (
            data.logs.problem_count,
            data.logs.activity_text(data.lang),
            data.elapsed_seconds,
        )
    };
    window.set_problem_count(i32::try_from(problems).unwrap_or(i32::MAX));
    if window.get_busy() && !window.get_cancelling() && !activity.is_empty() {
        window.set_activity_text(activity.into());
    }
    if !window.get_busy() && elapsed > 0 {
        window.set_elapsed_text(format_elapsed(elapsed).into());
    }
}

fn refresh_logs_inner(state: &SharedState, window: &AppWindow, force_scroll: bool) {
    refresh_log_status(state, window);
    if window.get_active_page() != 3 {
        return;
    }
    let live = window.get_live_log();
    let now = Instant::now();
    if !force_scroll
        && (window.invoke_log_selection_active()
            || (live
                && state
                    .borrow()
                    .log_scroll
                    .hold_until
                    .is_some_and(|until| now < until)))
    {
        state.borrow_mut().log_deferred = true;
        window.set_log_autoscroll_paused(true);
        return;
    }
    let detail = window.get_log_mode() == 1;
    let problems_only = !detail && window.get_issues_only();
    let query = window.get_log_query();
    let offset = window.invoke_log_scroll_offset();
    let (changed, action) = {
        let mut data = state.borrow_mut();
        data.log_deferred = false;
        let lang = data.lang;
        let last = data.last_log_revision;
        let revision = data
            .logs
            .update_view(lang, detail, problems_only, query.as_str());
        data.last_log_revision = Some(revision);
        if !live {
            data.log_scroll.record_programmatic_offset(offset);
        }
        (
            last != Some(revision),
            data.log_scroll.action_for_update(live, now),
        )
    };
    let notice = {
        let data = state.borrow();
        data.logs.view_notice(data.lang)
    };
    if window.get_log_notice().as_str() != notice {
        window.set_log_notice(notice.into());
    }
    if changed || force_scroll {
        apply_log_scroll_action(state, window, action);
        if changed {
            schedule_log_scroll_resync(state, window, action);
        }
    }
}

fn update_elapsed(state: &SharedState, window: &AppWindow) {
    let elapsed = {
        let mut state_ref = state.borrow_mut();
        let elapsed = state_ref
            .started
            .map_or(state_ref.elapsed_seconds, |started| {
                started.elapsed().as_secs()
            });
        if state_ref.last_elapsed_shown == Some(elapsed) {
            return;
        }
        state_ref.last_elapsed_shown = Some(elapsed);
        elapsed
    };
    let progress = u64::try_from(window.get_progress()).unwrap_or_default();
    let remaining = estimated_remaining(elapsed, progress);
    let eta = match remaining {
        Some(seconds) if window.get_busy() && !window.get_cancelling() => format!(
            "{} {}",
            tr(state.borrow().lang, "eta_remaining"),
            format_elapsed(seconds)
        ),
        _ => String::new(),
    };
    window.set_eta_text(eta.into());
    let text = format_elapsed(elapsed);
    if window.get_elapsed_text() != text.as_str() {
        window.set_elapsed_text(text.into());
    }
}

fn estimated_remaining(elapsed: u64, percent: u64) -> Option<u64> {
    (elapsed >= 5 && (1..99).contains(&percent))
        .then(|| elapsed.saturating_mul(100 - percent).div_ceil(percent))
}

fn open_output(state: &SharedState, window: &AppWindow) {
    let path = PathBuf::from(window.get_final_dir().trim());
    if !path.is_dir() {
        let lang = state.borrow().lang;
        show_dialog(
            state,
            window,
            tr(lang, "dialog_info_title").into(),
            tr(lang, "no_output").into(),
            tr(lang, "dialog_ok").into(),
            None,
            DialogAction::None,
        );
        return;
    }
    if let Err(error) = native::open_path(&path) {
        report_error(state, window, "open_failed", &error);
    }
}

fn copy_log(state: &SharedState, window: &AppWindow) {
    let text = state.borrow().logs.full_text();
    copy_log_text(state, window, &text);
}

fn copy_log_text(state: &SharedState, window: &AppWindow, text: &str) {
    match native::set_clipboard_text(window.window(), text) {
        Ok(()) => {
            let lang = state.borrow().lang;
            notify_text(state, window, tr(lang, "copy_ok").into(), Severity::Success);
        }
        Err(error) => report_error(state, window, "clipboard_failed", &error),
    }
}

fn export_log(state: &SharedState, window: &AppWindow) {
    let blocked = || {
        let data = state.borrow();
        data.native_dialog_open || data.close_when_done || data.export.is_some()
    };
    if window.get_dialog_open() || blocked() {
        return;
    }
    poll(state, window);
    if window.get_dialog_open() || blocked() {
        return;
    }
    let lang = state.borrow().lang;
    let Some(_guard) = NativeDialogGuard::enter(state, window) else {
        return;
    };
    let Some(path) = owned_file_dialog(window)
        .set_title(tr(lang, "select_log"))
        .set_file_name("DVD-Audio-Maker.log.txt")
        .add_filter(tr(lang, "text_filter"), &["txt", "log"])
        .save_file()
    else {
        return;
    };
    // Capture the confirmed log before the guard presents any queued dialog.
    // A retention prompt can keep the UI busy past the end of this task.
    let snapshot = state.borrow_mut().logs.snapshot(&path, lang);
    match snapshot {
        Ok(snapshot) => {
            state.borrow_mut().export = Some(ExportJob::Waiting { path, snapshot });
            window.set_exporting_log(true);
            configure_poll_timer(state, window, false);
        }
        Err(error) => show_error(
            state,
            window,
            format!("{}{error}", tr(lang, "export_failed")),
        ),
    }
}

fn advance_export(
    job: &mut Option<ExportJob>,
    blocked: bool,
    lang: Lang,
) -> Option<Result<(PathBuf, bool), String>> {
    if blocked {
        return None;
    }
    match job.take()? {
        ExportJob::Waiting { path, snapshot } => {
            let (tx, rx) = sync_channel(1);
            let started = thread::Builder::new()
                .name("export-log".into())
                .spawn(move || {
                    let incomplete = snapshot.is_incomplete();
                    let result = snapshot
                        .write(&path)
                        .map(|()| (path, incomplete))
                        .map_err(|error| error.to_string());
                    let _ = tx.send(result);
                });
            if let Err(error) = started {
                return Some(Err(error.to_string()));
            }
            *job = Some(ExportJob::Writing(rx));
            None
        }
        ExportJob::Writing(receiver) => match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Disconnected) => Some(Err(tr(lang, "worker_failed").into())),
            Err(TryRecvError::Empty) => {
                *job = Some(ExportJob::Writing(receiver));
                None
            }
        },
    }
}

fn discard_progress(state: &SharedState, window: &AppWindow, options: Box<AppOptions>) {
    let (tx, rx) = sync_channel(1);
    let result = thread::Builder::new()
        .name("delete-progress".into())
        .spawn(move || {
            let result = options.finish_task_checked();
            drop(options);
            let _ = tx.send(result);
        });
    if let Err(error) = result {
        report_error(state, window, "cleanup_failed", &error.to_string());
        return;
    }
    let lang = {
        let mut data = state.borrow_mut();
        data.cleanup = Some(rx);
        data.lang
    };
    window.set_cleaning(true);
    window.set_busy(true);
    window.set_cancelling(true);
    window.set_status_text(tr(lang, "cleaning").into());
    configure_poll_timer(state, window, false);
}

fn take_result<T>(
    pending: &mut Option<Receiver<Result<T, String>>>,
    lang: Lang,
) -> Option<Result<T, String>> {
    let result = match pending.as_ref()?.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err(tr(lang, "worker_failed").to_owned()),
    };
    *pending = None;
    Some(result)
}

fn poll_background(state: &SharedState, window: &AppWindow) {
    let lang = state.borrow().lang;
    let cleanup = take_result(&mut state.borrow_mut().cleanup, lang);
    if let Some(result) = cleanup {
        window.set_busy(false);
        window.set_cleaning(false);
        window.set_cancelling(false);
        let status_key = state.borrow().status_key;
        window.set_status_text(tr(lang, status_key).into());
        match result {
            Ok(()) => {
                let message = tr(lang, "progress_deleted");
                state.borrow_mut().logs.push_status(message, false);
                window.set_activity_text(message.into());
                refresh_logs(state, window);
                notify_text(state, window, message.into(), Severity::Success);
            }
            Err(error) => report_error(state, window, "cleanup_failed", &error),
        }
        configure_poll_timer(state, window, false);
    }
    let dialog_open = window.get_dialog_open();
    let exported = {
        let mut data = state.borrow_mut();
        let blocked = dialog_open || data.native_dialog_open || !data.pending_dialogs.is_empty();
        advance_export(&mut data.export, blocked, lang)
    };
    if let Some(result) = exported {
        window.set_exporting_log(false);
        match result {
            Ok((path, incomplete)) => {
                let message = state.borrow_mut().logs.push_export(path, incomplete, lang);
                window.set_activity_text(message.as_str().into());
                refresh_logs(state, window);
                let severity = if incomplete {
                    Severity::Warning
                } else {
                    Severity::Success
                };
                notify_text(state, window, message, severity);
            }
            Err(error) => show_error(
                state,
                window,
                format!("{}{error}", tr(lang, "export_failed")),
            ),
        }
        configure_poll_timer(state, window, false);
    }
}

fn show_retention(
    state: &SharedState,
    window: &AppWindow,
    options: Box<AppOptions>,
    cancelled: bool,
    error: &str,
) {
    let lang = state.borrow().lang;
    let title = if cancelled {
        tr(lang, "cancelled").to_owned()
    } else {
        tr(lang, "failed").to_owned()
    };
    let mut message = if cancelled {
        tr(lang, "cancelled_detail").to_owned()
    } else {
        phrase(
            lang,
            "制作失败。可保留进度以便下次继续；删除进度只会删除本次任务的中间文件，不会删除音源或已输出的 ISO。",
            "製作失敗。可保留進度以便下次繼續；刪除進度只會刪除本次任務的中間檔案，不會刪除音源或已輸出的 ISO。",
            "Production failed. Keep the resumable progress, or delete only this task's intermediate files. Source audio and published ISO files are not deleted.",
            "制作に失敗しました。進行状況を保持して後で続行するか、このタスクの中間ファイルだけを削除するかを選択してください。音源と出力済み ISO は削除されません。",
            "제작에 실패했습니다. 진행 상태를 유지하여 나중에 계속하거나 이 작업의 중간 파일만 삭제할 수 있습니다. 음원과 출력된 ISO는 삭제되지 않습니다.",
        )
    };
    if !error.trim().is_empty() {
        message.push_str("\n\n");
        message.push_str(&crate::logs::localized_detail(lang, error));
    }
    show_dialog(
        state,
        window,
        title,
        message,
        phrase(
            lang,
            "保留进度",
            "保留進度",
            "Keep progress",
            "進行状況を保持",
            "진행 상태 유지",
        ),
        Some(phrase(
            lang,
            "删除进度",
            "刪除進度",
            "Delete progress",
            "進行状況を削除",
            "진행 상태 삭제",
        )),
        DialogAction::Retention(options),
    );
}

fn show_close_confirmation(state: &SharedState, window: &AppWindow) {
    let lang = state.borrow().lang;
    show_dialog(
        state,
        window,
        tr(lang, "dialog_warning_title").into(),
        tr(lang, "running_confirm").into(),
        phrase(
            lang,
            "停止并退出",
            "停止並退出",
            "Stop and exit",
            "停止して終了",
            "중지하고 종료",
        ),
        Some(phrase(
            lang,
            "继续等待",
            "繼續等待",
            "Keep waiting",
            "待機を続ける",
            "계속 대기",
        )),
        DialogAction::Close,
    );
}

fn resolve_dialog(state: &SharedState, window: &AppWindow, outcome: DialogOutcome) {
    if !window.get_dialog_open() {
        return;
    }
    let action = {
        let mut state_ref = state.borrow_mut();
        std::mem::replace(&mut state_ref.dialog_action, DialogAction::None)
    };
    window.set_dialog_open(false);
    match (action, outcome) {
        (DialogAction::None, _)
        | (DialogAction::Recovery(_), DialogOutcome::Dismiss)
        | (DialogAction::Retention(_), DialogOutcome::Primary | DialogOutcome::Dismiss)
        | (
            DialogAction::Download(_) | DialogAction::RevealFile(_),
            DialogOutcome::Secondary | DialogOutcome::Dismiss,
        ) => {}
        (DialogAction::Close, DialogOutcome::Primary) => {
            state.borrow_mut().request_close();
            cancel_task(state, window);
        }
        (DialogAction::Close, DialogOutcome::Secondary | DialogOutcome::Dismiss) => {
            state.borrow_mut().close_when_done = false;
        }
        (
            DialogAction::Recovery(options),
            outcome @ (DialogOutcome::Primary | DialogOutcome::Secondary),
        ) => launch_task(
            state,
            window,
            *options,
            Some(outcome == DialogOutcome::Secondary),
        ),
        (DialogAction::Retention(options), DialogOutcome::Secondary) => {
            discard_progress(state, window, options);
        }
        (DialogAction::Download(update), DialogOutcome::Primary) => {
            start_update_download(state, window, update);
        }
        (DialogAction::RevealFile(path), DialogOutcome::Primary) => {
            if let Err(error) = native::reveal_in_explorer(&path) {
                let lang = state.borrow().lang;
                show_error(
                    state,
                    window,
                    format!("{}: {error}", tr(lang, "update_open_folder")),
                );
            }
        }
    }
    service_dialogs(state, window);
}

fn service_dialogs(state: &SharedState, window: &AppWindow) {
    if window.get_dialog_open() || state.borrow().native_dialog_open {
        return;
    }
    let next = state.borrow_mut().pending_dialogs.pop_front();
    if let Some(dialog) = next {
        present_dialog(state, window, dialog);
        return;
    }
    let should_quit = {
        let data = state.borrow();
        data.close_when_done
            && !data.busy
            && data.cleanup.is_none()
            && data.export.is_none()
            && data.update_download.is_none()
    };
    if should_quit {
        let _ = slint::quit_event_loop();
    }
}

fn report_error(state: &SharedState, window: &AppWindow, key: &str, detail: &str) {
    let lang = state.borrow().lang;
    show_error(state, window, format!("{}: {detail}", tr(lang, key)));
}

fn show_error(state: &SharedState, window: &AppWindow, message: String) {
    let lang = state.borrow().lang;
    state.borrow_mut().logs.push_status(&message, true);
    refresh_logs(state, window);
    show_dialog(
        state,
        window,
        tr(lang, "dialog_error_title").into(),
        message,
        tr(lang, "dialog_ok").into(),
        None,
        DialogAction::None,
    );
}

fn show_dialog(
    state: &SharedState,
    window: &AppWindow,
    title: String,
    message: String,
    primary: String,
    secondary: Option<String>,
    action: DialogAction,
) {
    let dialog = PendingDialog {
        title,
        message,
        primary,
        secondary,
        action,
    };
    if window.get_dialog_open()
        || state.borrow().native_dialog_open
        || !state.borrow().pending_dialogs.is_empty()
    {
        state.borrow_mut().pending_dialogs.push_back(dialog);
    } else {
        present_dialog(state, window, dialog);
    }
}

fn present_dialog(state: &SharedState, window: &AppWindow, dialog: PendingDialog) {
    window.set_dialog_destructive(matches!(&dialog.action, DialogAction::Close));
    state.borrow_mut().dialog_action = dialog.action;
    window.set_dialog_title(dialog.title.into());
    window.set_dialog_message(dialog.message.into());
    window.set_dialog_primary_label(dialog.primary.into());
    let show_secondary = dialog.secondary.is_some();
    window.set_dialog_secondary_label(dialog.secondary.unwrap_or_default().into());
    window.set_dialog_show_secondary(show_secondary);
    window.set_dialog_open(true);
    window.invoke_focus_dialog();
}

fn notify_text(state: &SharedState, window: &AppWindow, text: String, severity: Severity) {
    window.set_toast_severity(severity);
    window.set_toast_text(text.into());
    window.set_toast_visible(true);
    let timer = Timer::default();
    timer.start(TimerMode::SingleShot, Duration::from_secs(2), {
        let window = window.as_weak();
        move || {
            if let Some(window) = window.upgrade() {
                window.set_toast_visible(false);
            }
        }
    });
    state.borrow_mut().toast_timer = Some(timer);
}

fn task_is_running(state: &SharedState) -> bool {
    let data = state.borrow();
    data.busy || data.cleanup.is_some() || data.export.is_some()
}

fn show_update_busy_wait(state: &SharedState, window: &AppWindow) {
    let lang = state.borrow().lang;
    show_dialog(
        state,
        window,
        tr(lang, "update_available_title").into(),
        tr(lang, "update_busy_wait").into(),
        tr(lang, "dialog_ok").into(),
        None,
        DialogAction::None,
    );
}

fn start_update_download(
    state: &SharedState,
    window: &AppWindow,
    update: dvda_core::updates::Update,
) {
    let lang = {
        let data = state.borrow();
        if data.update_download.is_some() || data.update_check.is_some() || data.close_when_done {
            return;
        }
        data.lang
    };
    if task_is_running(state) {
        show_update_busy_wait(state, window);
        return;
    }
    let version = update.version.clone();
    let initial_progress = download_progress(0, update.size);
    let (sender, receiver) = channel();
    let worker = updates::CancelSignal::new().and_then(|cancel| {
        let flag = cancel.clone();
        thread::Builder::new()
            .name("update-download".into())
            .spawn(move || {
                let result = updates::download_update(&update, &flag, |event| {
                    if sender.send(event).is_err() {
                        flag.cancel();
                    }
                });
                let _ = sender.send(DownloadEvent::Finished(result));
            })?;
        Ok(cancel)
    });
    let cancel = match worker {
        Ok(cancel) => cancel,
        Err(error) => {
            show_error(
                state,
                window,
                tr(lang, "update_open_failed").replace("{0}", &error.to_string()),
            );
            return;
        }
    };
    window.set_update_download_text(
        tr(lang, "update_downloading")
            .replace("{0}", &version)
            .into(),
    );
    window.set_update_download_progress(initial_progress);
    state.borrow_mut().update_download = Some(UpdateDownload {
        receiver,
        cancel,
        version,
    });
    window.set_downloading_update(true);
    configure_poll_timer(state, window, false);
}

fn download_progress(downloaded: u64, total: Option<u64>) -> f32 {
    let Some(total) = total.filter(|&size| size > 0) else {
        return -1.0;
    };
    let thousandths = u128::from(downloaded.min(total)) * 1000 / u128::from(total);
    f32::from(u16::try_from(thousandths).unwrap_or(1000)) / 1000.0
}

fn poll_update_download(state: &SharedState, window: &AppWindow) {
    let (result, lang) = {
        let data = state.borrow();
        let Some(download) = &data.update_download else {
            return;
        };
        let result = loop {
            match download.receiver.try_recv() {
                Ok(DownloadEvent::Progress { downloaded, total }) => {
                    window.set_update_download_progress(download_progress(downloaded, total));
                }
                Ok(DownloadEvent::Verifying) => {
                    window.set_update_download_progress(-1.0);
                    window.set_update_download_text(
                        tr(data.lang, "update_verifying")
                            .replace("{0}", &download.version)
                            .into(),
                    );
                }
                Ok(DownloadEvent::Finished(result)) => break result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    break Err(UpdateDownloadError::Transport);
                }
            }
        };
        (result, data.lang)
    };
    let Some(download) = state.borrow_mut().update_download.take() else {
        return;
    };
    configure_poll_timer(state, window, false);
    if download.cancel.is_cancelled() || matches!(result, Err(UpdateDownloadError::Cancelled)) {
        drop(result);
        if !state.borrow().close_when_done {
            notify_text(
                state,
                window,
                tr(lang, "update_cancelled").into(),
                Severity::Info,
            );
        }
    } else {
        finish_update_download(state, window, result, &download.cancel);
    }
    window.set_downloading_update(false);
    window.set_update_download_progress(0.0);
    window.set_update_download_text("".into());
}

fn finish_update_download(
    state: &SharedState,
    window: &AppWindow,
    result: Result<DownloadOutcome, UpdateDownloadError>,
    cancel: &updates::CancelSignal,
) {
    let lang = state.borrow().lang;
    let applied = match result {
        Ok(DownloadOutcome::ReadyToRestart(staged)) => {
            if task_is_running(state)
                || state.borrow().native_dialog_open
                || window.get_dialog_open()
            {
                show_update_busy_wait(state, window);
                return;
            }
            window.set_update_download_text(tr(lang, "update_applying").into());
            autosave(state, window);
            updates::apply_staged_update_and_relaunch(
                staged,
                state.borrow().language_arg.as_deref(),
                cancel,
            )
        }
        Ok(DownloadOutcome::SavedReadOnly(saved)) => {
            Ok(updates::ApplyOutcome::SavedReadOnly(saved))
        }
        Err(error) => Err(error.localized(lang)),
    };
    let error = match applied {
        Ok(updates::ApplyOutcome::Relaunched) => {
            state.borrow_mut().close_when_done = true;
            let _ = slint::quit_event_loop();
            return;
        }
        Ok(updates::ApplyOutcome::SavedReadOnly(saved)) => {
            let saved_path = saved.keep();
            state.borrow_mut().update = None;
            window.set_update_version("".into());
            show_dialog(
                state,
                window,
                tr(lang, "update_available_title").into(),
                tr(lang, "update_saved_readonly").replace("{0}", &saved_path.to_string_lossy()),
                tr(lang, "update_open_folder").into(),
                Some(tr(lang, "dialog_close").into()),
                DialogAction::RevealFile(saved_path),
            );
            return;
        }
        Err(error) => error,
    };
    show_error(
        state,
        window,
        tr(lang, "update_download_failed").replace("{0}", &error),
    );
}

fn start_update_check(state: &SharedState, window: &AppWindow, manual: bool) {
    if state.borrow().update_download.is_some() || state.borrow().close_when_done {
        return;
    }
    if state.borrow().update_check.is_some() {
        if manual {
            state.borrow_mut().update_check = None;
            window.set_checking_updates(false);
            configure_poll_timer(state, window, false);
        }
        return;
    }
    let (sender, receiver) = sync_channel(1);
    let cancel = match updates::CancelSignal::new() {
        Ok(cancel) => cancel,
        Err(error) => {
            if manual {
                show_error(state, window, error.to_string());
            }
            return;
        }
    };
    let flag = cancel.clone();
    let result = thread::Builder::new()
        .name("update-check".into())
        .spawn(move || {
            let _ = sender.send(updates::check(&flag));
        });
    if let Err(error) = result {
        if manual {
            show_error(state, window, error.to_string());
        }
        return;
    }
    state.borrow_mut().update_check = Some(UpdateCheck {
        receiver,
        cancel,
        manual,
        started: Instant::now(),
    });
    window.set_checking_updates(true);
    configure_poll_timer(state, window, false);
}

fn show_update(state: &SharedState, window: &AppWindow) {
    if state.borrow().update_download.is_some() || state.borrow().close_when_done {
        return;
    }
    let lang = state.borrow().lang;
    let Some((update, notes)) = state.borrow().update.clone() else {
        return;
    };
    let mut message = tr(lang, "update_available_message").replace("{0}", &update.version);
    if !notes.is_empty() {
        message.push_str("\n\n");
        message.push_str(&notes);
    }
    show_dialog(
        state,
        window,
        tr(lang, "update_available_title").into(),
        message,
        tr(lang, "update_download").into(),
        Some(tr(lang, "update_later").into()),
        DialogAction::Download(update),
    );
}

fn poll_update(state: &SharedState, window: &AppWindow) {
    let (result, manual, lang) = {
        let mut data = state.borrow_mut();
        let Some(check) = &data.update_check else {
            return;
        };
        let result = match check.receiver.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) if check.started.elapsed() < updates::CHECK_TIMEOUT => return,
            Err(TryRecvError::Empty) => Err(UpdateCheckError::Timeout),
            Err(TryRecvError::Disconnected) => Err(UpdateCheckError::Transport),
        };
        let manual = check.manual;
        data.update_check = None;
        (result, manual, data.lang)
    };
    configure_poll_timer(state, window, false);
    window.set_checking_updates(false);
    match result {
        Ok(Some((update, notes))) => {
            window.set_update_version(update.version.as_str().into());
            state.borrow_mut().update = Some((update, notes));
            if manual {
                show_update(state, window);
            }
        }
        Ok(None) => {
            state.borrow_mut().update = None;
            window.set_update_version("".into());
            if manual {
                show_dialog(
                    state,
                    window,
                    tr(lang, "check_updates").into(),
                    tr(lang, "update_none").into(),
                    tr(lang, "dialog_ok").into(),
                    None,
                    DialogAction::None,
                );
            }
        }
        Err(error) if manual => {
            show_dialog(
                state,
                window,
                tr(lang, "dialog_error_title").into(),
                error.localized(lang),
                tr(lang, "dialog_ok").into(),
                None,
                DialogAction::None,
            );
        }
        Err(_) => {}
    }
}

fn owned_file_dialog(window: &AppWindow) -> rfd::FileDialog {
    let handle = window.window().window_handle();
    if handle.window_handle().is_ok() {
        rfd::FileDialog::new().set_parent(&handle)
    } else {
        rfd::FileDialog::new()
    }
}

fn file_dialog_at(window: &AppWindow, current: &str) -> rfd::FileDialog {
    let mut dialog = owned_file_dialog(window);
    let path = Path::new(current);
    let folder = if path.is_dir() {
        Some(path)
    } else {
        path.parent().filter(|parent| parent.is_dir())
    };
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    dialog
}

fn lang_from_index(index: i32) -> Lang {
    match index {
        1 => Lang::ZhHant,
        2 => Lang::En,
        3 => Lang::Ja,
        4 => Lang::Ko,
        _ => Lang::Zh,
    }
}

fn language_index(lang: Lang) -> i32 {
    match lang {
        Lang::Zh => 0,
        Lang::ZhHant => 1,
        Lang::En => 2,
        Lang::Ja => 3,
        Lang::Ko => 4,
    }
}

fn format_elapsed(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn error_advice(lang: Lang, error: &str) -> &'static str {
    let lower = error.to_ascii_lowercase();
    let key = if lower.contains("access is denied")
        || lower.contains("permission denied")
        || lower.contains("os error 5")
    {
        "advice_permission"
    } else if lower.contains("timed out") || lower.contains("timeout") {
        "advice_timeout"
    } else {
        "advice_general"
    };
    tr(lang, key)
}

fn setting_help(lang: Lang, key: &str) -> String {
    static HELP: OnceLock<HashMap<String, String>> = OnceLock::new();
    HELP.get_or_init(|| {
        serde_json::from_str(include_str!("../locales/help.json")).expect("embedded settings help")
    })
    .get(key)
    .map_or_else(String::new, |text| {
        dvda_core::localization::translate(lang.code(), text)
    })
}

fn interface_text(lang: Lang, key: &str) -> &'static str {
    tr(lang, key)
}

fn phrase(lang: Lang, zh: &str, hant: &str, en: &str, ja: &str, ko: &str) -> String {
    match lang {
        Lang::Zh => zh,
        Lang::ZhHant => hant,
        Lang::En => en,
        Lang::Ja => ja,
        Lang::Ko => ko,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_completion_retires_only_outstanding_stop_prompts() {
        let mut state = AppState::new(Lang::En, None, None, DefaultProfileStore::discover());
        state.dialog_action = DialogAction::Close;
        for action in [DialogAction::None, DialogAction::Close] {
            state.pending_dialogs.push_back(PendingDialog {
                title: String::new(),
                message: String::new(),
                primary: String::new(),
                secondary: None,
                action,
            });
        }
        assert!(state.expire_close_prompt());
        assert!(matches!(state.dialog_action, DialogAction::None));
        assert_eq!(state.pending_dialogs.len(), 1);
        assert!(!state.close_when_done);
        state.dialog_action = DialogAction::Download(dvda_core::updates::Update {
            version: "v1.3".into(),
            download_url: "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe".into(),
            size: Some(65_536),
            sha256: Some("ab".repeat(32)),
        });
        state.close_when_done = true;
        assert!(!state.expire_close_prompt());
        assert!(matches!(state.dialog_action, DialogAction::Download(_)));
        assert!(state.close_when_done);
    }

    #[test]
    fn elapsed_format_handles_long_tasks() {
        assert_eq!(format_elapsed(0), "00:00:00");
        assert_eq!(format_elapsed(3661), "01:01:01");
        assert_eq!(format_elapsed(360_000), "100:00:00");
    }

    #[test]
    fn confirmed_export_waits_for_dialogs_and_writes_the_original_snapshot_once() {
        let path =
            std::env::temp_dir().join(format!("dvda-deferred-export-{}.log", std::process::id()));
        let mut logs = LogStore::new();
        logs.push("first task");
        let mut export = Some(ExportJob::Waiting {
            path: path.clone(),
            snapshot: logs.snapshot(&path, Lang::En).unwrap(),
        });
        logs.clear();
        logs.push("next task");
        for _ in 0..2 {
            assert!(advance_export(&mut export, true, Lang::En).is_none());
            assert!(matches!(export, Some(ExportJob::Waiting { .. })));
        }
        assert!(advance_export(&mut export, false, Lang::En).is_none());
        assert!(matches!(export, Some(ExportJob::Writing(_))));
        let deadline = Instant::now() + Duration::from_secs(5);
        let result = loop {
            if let Some(done) = advance_export(&mut export, false, Lang::En) {
                break done.unwrap();
            }
            assert!(Instant::now() < deadline, "deferred export timed out");
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(result, (path.clone(), true));
        let contents = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(contents.contains("first task"));
        assert!(!contents.contains("next task"));
        assert!(advance_export(&mut export, false, Lang::En).is_none());
        assert!(export.is_none());
    }

    #[test]
    fn dismissing_an_update_check_signals_its_worker() {
        let (_tx, receiver) = sync_channel(1);
        let flag = updates::CancelSignal::new().unwrap();
        let check = UpdateCheck {
            receiver,
            cancel: flag.clone(),
            started: Instant::now(),
            manual: true,
        };
        drop(check);
        assert!(flag.is_cancelled());
    }

    #[test]
    fn closing_cancels_the_worker_and_discards_a_queued_replacement() {
        let mut state = AppState::new(Lang::En, Some("ja"), None, DefaultProfileStore::discover());
        assert_eq!(state.language_arg.as_deref(), Some("ja"));
        let (sender, receiver) = channel();
        let cancel = updates::CancelSignal::new().unwrap();
        state.update_download = Some(UpdateDownload {
            receiver,
            cancel: cancel.clone(),
            version: "v1.3".into(),
        });
        let staged_path =
            std::env::temp_dir().join(format!("dvda-queued-{}.tmp", std::process::id()));
        std::fs::File::create_new(&staged_path).unwrap();
        sender
            .send(DownloadEvent::Finished(Ok(
                DownloadOutcome::ReadyToRestart(updates::StagedExecutable {
                    file: updates::TempFileGuard::new(&staged_path),
                    target_exe: staged_path.with_extension("exe"),
                    filename: "DVD-Audio-Maker-v1.3-win-x64.exe".into(),
                    version: "v1.3".into(),
                    sha256: String::new(),
                }),
            )))
            .unwrap();
        state.request_close();
        assert!(state.close_when_done);
        assert!(cancel.is_cancelled());
        drop(state);
        assert!(!staged_path.exists());
    }

    #[test]
    fn download_progress_handles_unknown_and_extreme_sizes() {
        assert!(download_progress(1, None) < 0.0);
        assert!(download_progress(1, Some(0)) < 0.0);
        assert!((download_progress(1, Some(2)) - 0.5).abs() < f32::EPSILON);
        assert!((download_progress(u64::MAX, Some(u64::MAX - 1)) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn eta_excludes_warmup_and_completion() {
        assert_eq!(estimated_remaining(2, 20), None);
        assert_eq!(estimated_remaining(10, 0), None);
        assert_eq!(estimated_remaining(60, 25), Some(180));
        assert_eq!(estimated_remaining(600, 99), None);
    }

    #[test]
    fn language_indices_round_trip() {
        for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
            assert_eq!(lang_from_index(language_index(lang)), lang);
        }
    }

    #[test]
    fn os_visual_env_resolves_three_state_theme_and_high_contrast() {
        let light_os = OsVisualEnv {
            system_dark: false,
            animations_enabled: true,
            high_contrast: None,
            accent: AccentPalette::default_blue(),
        };
        assert!(!light_os.effective_dark(0));
        assert!(!light_os.effective_dark(1));
        assert!(light_os.effective_dark(2));

        let dark_os = OsVisualEnv {
            system_dark: true,
            animations_enabled: false,
            high_contrast: None,
            accent: AccentPalette::default_blue(),
        };
        assert!(dark_os.effective_dark(0));
        assert!(!dark_os.effective_dark(1));
        assert!(dark_os.effective_dark(2));

        let rose_os = OsVisualEnv {
            accent: AccentPalette::from_base_rgb([0xE3, 0x00, 0x8C]),
            ..light_os
        };
        assert_ne!(light_os, rose_os);
    }

    #[test]
    fn sidebar_and_menu_font_text_match_current_ui() {
        for (lang, label) in [
            (Lang::Zh, "高级设置"),
            (Lang::ZhHant, "進階設定"),
            (Lang::En, "Advanced settings"),
            (Lang::Ja, "詳細設定"),
            (Lang::Ko, "고급 설정"),
        ] {
            assert_eq!(tr(lang, "advanced"), label);
            let help = setting_help(lang, "DVDA_MENU_FONT");
            assert!(help.contains("Noto CJK"), "{lang:?}: {help}");
        }
    }

    #[test]
    fn every_layout_lookup_is_translated() {
        let layout = include_str!("../ui/app.slint");
        let mut keys = Vec::new();
        for (marker, is_interface) in [("lookup(", true), ("field-help(", false)] {
            let mut rest = layout;
            while let Some(start) = rest.find(marker) {
                rest = &rest[start + marker.len()..];
                let Some(arg_end) = rest.find(',') else {
                    break;
                };
                let mut expr = &rest[..arg_end];
                while let Some(quote) = expr.find('"') {
                    expr = &expr[quote + 1..];
                    let Some(end) = expr.find('"') else {
                        break;
                    };
                    keys.push((is_interface, &expr[..end]));
                    expr = &expr[end + 1..];
                }
            }
        }
        assert!(keys.len() > 60, "found only {} lookups", keys.len());
        assert!(
            keys.contains(&(true, "cancel_update")) && keys.contains(&(true, "check_updates")),
            "ternary lookup keys should be covered"
        );
        for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
            for &(is_interface, key) in &keys {
                let text = if is_interface {
                    interface_text(lang, key).to_owned()
                } else {
                    setting_help(lang, key)
                };
                assert!(!text.trim().is_empty(), "{lang:?}: {key}");
            }
        }
    }

    #[test]
    fn status_kinds_match_layout_glyphs() {
        assert_eq!(status_kind(TaskStatus::Succeeded), 2);
        assert_eq!(status_kind(TaskStatus::Failed), 3);
        assert_eq!(status_kind(TaskStatus::Cancelled), 4);
        assert_eq!(STATUS_RUNNING, 1);
    }

    #[test]
    fn log_layout_changes_do_not_pause_or_extend_auto_scroll() {
        let start = Instant::now();
        let mut tracker = LogScrollTracker::new();
        tracker.record_programmatic_offset(688.0);
        tracker.observe(779.0, 960.0, start);
        assert_eq!(
            tracker.action_for_update(true, start),
            LogScrollAction::FollowBottom
        );

        tracker.user_scrolled(960.0, 960.0, start);
        tracker.observe(900.0, 1100.0, start);
        assert!(tracker.hold_until.is_none());

        // A wheel animation changes the offset after the event, at the same height.
        tracker.user_scrolled(1100.0, 1100.0, start);
        tracker.observe(900.0, 1100.0, start);
        let deadline = start + LOG_SCROLL_HOLD_DURATION;
        assert_eq!(tracker.hold_until, Some(deadline));
        tracker.observe(850.0, 1200.0, start + Duration::from_secs(9));
        assert_eq!(tracker.hold_until, Some(deadline));
        tracker.observe(850.0, 1200.0, deadline);
        assert!(tracker.hold_until.is_none());
    }

    #[test]
    fn log_scroll_holds_ten_seconds_and_resumes_after_expiry() {
        let start = Instant::now();
        let mut tracker = LogScrollTracker::new();
        tracker.record_programmatic_offset(600.0);
        assert_eq!(
            tracker.action_for_update(true, start),
            LogScrollAction::FollowBottom
        );

        // User scrolls up to review earlier output.
        tracker.user_scrolled(220.0, 600.0, start);
        match tracker.action_for_update(true, start + Duration::from_secs(5)) {
            LogScrollAction::HoldAt(offset) => assert!((offset - 220.0).abs() < 0.01),
            other => panic!("expected HoldAt(220.0), got {other:?}"),
        }

        // New log arrivals without user scrolling must not extend the hold window.
        tracker.record_programmatic_offset(220.0);
        tracker.observe(220.0, 680.0, start + Duration::from_secs(6));
        match tracker.action_for_update(true, start + Duration::from_secs(9)) {
            LogScrollAction::HoldAt(offset) => assert!((offset - 220.0).abs() < 0.01),
            other => panic!("expected HoldAt(220.0), got {other:?}"),
        }

        // Once the 10-second hold expires, tail-following resumes on the next update.
        assert_eq!(
            tracker.action_for_update(true, start + LOG_SCROLL_HOLD_DURATION),
            LogScrollAction::FollowBottom
        );
    }

    #[test]
    fn log_scroll_clears_hold_early_when_dragged_back_to_bottom() {
        let start = Instant::now();
        let mut tracker = LogScrollTracker::new();
        tracker.record_programmatic_offset(800.0);

        tracker.user_scrolled(300.0, 800.0, start);
        assert!(matches!(
            tracker.action_for_update(true, start + Duration::from_secs(1)),
            LogScrollAction::HoldAt(_)
        ));

        // Continued dragging updates the held position and refreshes the 10s window.
        tracker.user_scrolled(180.0, 800.0, start + Duration::from_secs(3));
        match tracker.action_for_update(true, start + Duration::from_secs(11)) {
            LogScrollAction::HoldAt(offset) => assert!((offset - 180.0).abs() < 0.01),
            other => panic!("expected refreshed HoldAt(180.0), got {other:?}"),
        }

        // Dragging back to the bottom (within tolerance) resumes live follow immediately.
        tracker.user_scrolled(797.5, 800.0, start + Duration::from_secs(12));
        assert_eq!(
            tracker.action_for_update(true, start + Duration::from_secs(12)),
            LogScrollAction::FollowBottom
        );
    }

    #[test]
    fn log_scroll_respects_live_log_off_and_ignores_bottom_clamps() {
        let start = Instant::now();
        let mut tracker = LogScrollTracker::new();
        tracker.record_programmatic_offset(500.0);

        // Window resize shrinks max_scroll while staying at the bottom: no false hold.
        tracker.observe(420.0, 420.0, start);
        assert_eq!(
            tracker.action_for_update(true, start),
            LogScrollAction::FollowBottom
        );
        assert_eq!(
            tracker.action_for_update(false, start),
            LogScrollAction::KeepCurrent(420.0)
        );
    }

    #[test]
    fn license_paragraphs_reflow_hard_wrapping_but_preserve_paragraphs() {
        use slint::Model;

        let model = license_model(
            "GNU GENERAL PUBLIC LICENSE\nVersion 3, 29 June 2007\n\nPreamble\n\nThe licenses\nare designed\n\n一、项目本身\nBody text",
        );
        assert_eq!(model.row_count(), 6);
        assert_eq!(model.row_data(0).unwrap().kind, LicenseParagraphKind::Title);
        assert_eq!(
            model.row_data(0).unwrap().text.as_str(),
            "GNU GENERAL PUBLIC LICENSE"
        );
        assert_eq!(
            model.row_data(1).unwrap().kind,
            LicenseParagraphKind::Subtitle
        );
        assert_eq!(
            model.row_data(1).unwrap().text.as_str(),
            "Version 3, 29 June 2007"
        );
        assert_eq!(
            paragraph_kind(1, "Version 3, 29 June 2007"),
            LicenseParagraphKind::Subtitle
        );
        assert_eq!(
            model.row_data(2).unwrap().kind,
            LicenseParagraphKind::Heading
        );
        assert_eq!(
            model.row_data(3).unwrap().text.as_str(),
            "The licenses are designed"
        );
        assert_eq!(
            model.row_data(4).unwrap().kind,
            LicenseParagraphKind::Heading
        );
        assert_eq!(model.row_data(4).unwrap().text.as_str(), "一、项目本身");
        assert_eq!(model.row_data(5).unwrap().kind, LicenseParagraphKind::Body);
        assert_eq!(model.row_data(5).unwrap().text.as_str(), "Body text");
    }
}
