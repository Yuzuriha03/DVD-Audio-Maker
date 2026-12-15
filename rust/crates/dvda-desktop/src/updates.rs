use std::{
    cell::UnsafeCell,
    ffi::c_void,
    fmt, mem,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use dvda_core::updates::{Platform, RELEASE_API_URL, Update, UpdateError, select_update};

use crate::i18n::Lang;

const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
const WINHTTP_OPTION_DISABLE_FEATURE: u32 = 63;
const WINHTTP_DISABLE_REDIRECTS: u32 = 2;
const ERROR_WINHTTP_TIMEOUT: i32 = 12_002;
const ERROR_INVALID_DATA: u32 = 13;
const WINHTTP_FLAG_ASYNC: u32 = 0x1000_0000;
const WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE: u32 = 0x0002_0000;
const WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE: u32 = 0x0004_0000;
const WINHTTP_CALLBACK_STATUS_READ_COMPLETE: u32 = 0x0008_0000;
const WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING: u32 = 0x0000_0800;
const WINHTTP_CALLBACK_STATUS_REQUEST_ERROR: u32 = 0x0020_0000;
const WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE: u32 = 0x0040_0000;
const WINHTTP_CALLBACK_FLAG_COMPLETIONS: u32 = WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING
    | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR;
const WINHTTP_OPTION_CONTEXT_VALUE: u32 = 45;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_CANCELLED: u32 = WAIT_OBJECT_0 + 1;
const WAIT_TIMEOUT: u32 = 258;
const FORMAT_MESSAGE_FROM_HMODULE: u32 = 0x0000_0800;
const FORMAT_MESSAGE_IGNORE_INSERTS: u32 = 0x0000_0200;
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const READ_BUFFER_BYTES: usize = 16 * 1024;
pub(crate) const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
const PRODUCT_VERSION: &str = env!("DVDA_DESKTOP_PRODUCT_VERSION");

pub(crate) fn update_version() -> &'static str {
    PRODUCT_VERSION.trim().trim_start_matches(['v', 'V'])
}

pub(crate) fn display_version() -> String {
    format!("v{}", update_version())
}

/// Waitable cancellation shared by the update UI and its background worker.
/// The manual-reset event avoids periodic polling while a `WinHTTP` operation
/// is in flight, including when cancellation happens before the wait begins.
#[derive(Clone)]
pub(crate) struct CancelSignal {
    inner: Arc<CancelState>,
}

struct CancelState {
    requested: AtomicBool,
    event: OwnedHandle,
}

impl CancelSignal {
    pub(crate) fn new() -> std::io::Result<Self> {
        let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if event.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self {
            // SAFETY: CreateEventW returned a non-null event handle owned here.
            inner: Arc::new(CancelState {
                requested: AtomicBool::new(false),
                event: unsafe { OwnedHandle::from_raw_handle(event) },
            }),
        })
    }

    pub(crate) fn cancel(&self) {
        self.inner.requested.store(true, Ordering::Release);
        unsafe {
            SetEvent(self.inner.event.as_raw_handle());
        }
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.inner.requested.load(Ordering::Acquire)
    }

    fn event(&self) -> *mut c_void {
        self.inner.event.as_raw_handle()
    }
}

/// Check GitHub for a newer stable Windows release. Every network operation
/// shares one fifteen-second deadline. Asynchronous `WinHTTP` completions and
/// cancellation are awaited together, so cancellation promptly wakes an
/// in-flight request without periodic polling.
pub(crate) fn check(cancel: &CancelSignal) -> Result<Option<(Update, String)>, UpdateCheckError> {
    check_with_timeout(cancel, CHECK_TIMEOUT)
}

#[allow(
    clippy::too_many_lines,
    reason = "The asynchronous request lifecycle stays together so every handle and context release is visible"
)]
fn check_with_timeout(
    cancel: &CancelSignal,
    timeout: Duration,
) -> Result<Option<(Update, String)>, UpdateCheckError> {
    let deadline = Instant::now() + timeout;
    ensure_active(cancel, deadline)?;
    let (host, port, path) =
        parse_https_url(RELEASE_API_URL).map_err(|_| UpdateCheckError::Transport)?;
    let agent = wide("DVD-Audio-Maker");
    let session = Session(unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_ASYNC,
        )
    });
    if session.0.is_null() {
        return Err(network_error(NetworkStage::Open, cancel, deadline));
    }
    if unsafe {
        WinHttpSetStatusCallback(
            session.0,
            Some(http_status_callback),
            WINHTTP_CALLBACK_FLAG_COMPLETIONS,
            0,
        )
    } == usize::MAX
    {
        return Err(network_error(NetworkStage::Open, cancel, deadline));
    }
    set_connect_timeouts(session.0, cancel, deadline)?;
    let host = wide(&host);
    ensure_active(cancel, deadline)?;
    let connect = Connect(unsafe { WinHttpConnect(session.0, host.as_ptr(), port, 0) });
    if connect.0.is_null() {
        return Err(network_error(NetworkStage::Connect, cancel, deadline));
    }
    ensure_active(cancel, deadline)?;
    let verb = wide("GET");
    let path = wide(&path);
    // The request context keeps its own strong reference until WinHTTP
    // delivers HANDLE_CLOSING, even if closing the handle returns first.
    let completion = Arc::new(Completion::new(cancel, deadline)?);
    let request = Request(unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if request.0.is_null() {
        return Err(network_error(NetworkStage::OpenRequest, cancel, deadline));
    }
    let completion_context = Arc::as_ptr(&completion);
    let context = completion_context.cast::<c_void>() as usize;
    // WinHttpCloseHandle can return before its final status callback. The
    // callback owns this strong reference until HANDLE_CLOSING arrives.
    unsafe {
        Arc::increment_strong_count(completion_context);
    }
    let context_size = u32::try_from(mem::size_of::<usize>()).unwrap_or(0);
    if unsafe {
        WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_CONTEXT_VALUE,
            (&raw const context).cast(),
            context_size,
        )
    } == 0
    {
        unsafe {
            Arc::decrement_strong_count(completion_context);
        }
        return Err(network_error(
            NetworkStage::ConfigureRequest,
            cancel,
            deadline,
        ));
    }
    let disabled = WINHTTP_DISABLE_REDIRECTS;
    if unsafe {
        WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&raw const disabled).cast(),
            4,
        )
    } == 0
    {
        return Err(network_error(
            NetworkStage::ConfigureRequest,
            cancel,
            deadline,
        ));
    }
    // Sending also performs name resolution and connection establishment.
    set_connect_timeouts(request.0, cancel, deadline)?;
    let headers = wide("Accept: application/vnd.github+json\r\n");
    ensure_active(cancel, deadline)?;
    completion.arm();
    if unsafe {
        WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            ptr::null_mut(),
            0,
            0,
            context,
        )
    } == 0
    {
        return Err(network_error(NetworkStage::SendRequest, cancel, deadline));
    }
    completion.wait(
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE,
        cancel,
        deadline,
        NetworkStage::SendRequest,
    )?;
    set_timeouts(request.0, cancel, deadline)?;
    completion.arm();
    if unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) } == 0 {
        return Err(network_error(
            NetworkStage::ReceiveResponse,
            cancel,
            deadline,
        ));
    }
    completion.wait(
        WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE,
        cancel,
        deadline,
        NetworkStage::ReceiveResponse,
    )?;
    require_http_ok(&request, cancel, deadline)?;
    let response = read_release_json(&request, &completion, cancel, deadline)?;
    ensure_active(cancel, deadline)?;
    let platform = if cfg!(target_arch = "aarch64") {
        Platform::WindowsArm64
    } else {
        Platform::WindowsX64
    };
    let update =
        select_update(update_version(), &response, platform).map_err(UpdateCheckError::Update)?;
    ensure_active(cancel, deadline)?;
    Ok(update.map(|update| {
        let notes = release_notes(&response);
        (update, notes)
    }))
}

fn set_timeouts(
    handle: HInternet,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<(), UpdateCheckError> {
    let timeout = remaining_timeout_ms(cancel, deadline)?;
    if unsafe { WinHttpSetTimeouts(handle, timeout, timeout, timeout, timeout) } == 0 {
        return Err(network_error(
            NetworkStage::ConfigureTimeouts,
            cancel,
            deadline,
        ));
    }
    Ok(())
}

fn set_connect_timeouts(
    handle: HInternet,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<(), UpdateCheckError> {
    let remaining = remaining_timeout_ms(cancel, deadline)?;
    let (resolve, connect) = split_connect_timeout(remaining);
    if unsafe { WinHttpSetTimeouts(handle, resolve, connect, remaining, remaining) } == 0 {
        return Err(network_error(
            NetworkStage::ConfigureTimeouts,
            cancel,
            deadline,
        ));
    }
    Ok(())
}

/// Name resolution and connection each have their own `WinHTTP` timeout. Split
/// the remaining budget so their sum cannot exceed the overall deadline.
fn split_connect_timeout(timeout_ms: i32) -> (i32, i32) {
    if timeout_ms <= 1 {
        return (1, 1);
    }
    let resolve = timeout_ms / 2;
    (resolve, timeout_ms - resolve)
}

fn remaining_timeout_ms(cancel: &CancelSignal, deadline: Instant) -> Result<i32, UpdateCheckError> {
    ensure_active(cancel, deadline)?;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(UpdateCheckError::Timeout);
    }
    // Round up so a sub-millisecond remainder never turns into a zero timeout.
    let millis = remaining.as_millis().max(1);
    Ok(i32::try_from(millis)
        .unwrap_or(i32::MAX)
        .min(i32::try_from(CHECK_TIMEOUT.as_millis()).unwrap_or(i32::MAX)))
}

fn ensure_active(cancel: &CancelSignal, deadline: Instant) -> Result<(), UpdateCheckError> {
    if cancel.is_cancelled() {
        return Err(UpdateCheckError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(UpdateCheckError::Timeout);
    }
    Ok(())
}

fn network_error(stage: NetworkStage, cancel: &CancelSignal, deadline: Instant) -> UpdateCheckError {
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    network_error_code(stage, cancel, deadline, code)
}

fn network_error_code(
    stage: NetworkStage,
    cancel: &CancelSignal,
    deadline: Instant,
    code: i32,
) -> UpdateCheckError {
    if cancel.is_cancelled() {
        return UpdateCheckError::Cancelled;
    }
    if Instant::now() >= deadline || code == ERROR_WINHTTP_TIMEOUT {
        return UpdateCheckError::Timeout;
    }
    UpdateCheckError::Network {
        stage,
        code: u32::try_from(code).ok(),
        detail: network_error_detail(code),
    }
}

fn network_error_detail(code: i32) -> String {
    if (12_000..=12_199).contains(&code) {
        if let Some(detail) = winhttp_error_message(code) {
            return format!("{code}: {detail}");
        }
    }
    std::io::Error::from_raw_os_error(code).to_string()
}

fn winhttp_error_message(code: i32) -> Option<String> {
    let module_name = wide("winhttp.dll");
    let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let mut buffer = [0_u16; 1024];
    let length = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_IGNORE_INSERTS,
            module,
            u32::try_from(code).ok()?,
            0,
            buffer.as_mut_ptr(),
            u32::try_from(buffer.len()).unwrap_or(1024),
            ptr::null(),
        )
    };
    let length = usize::try_from(length).ok()?;
    let text = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]);
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn require_http_ok(
    request: &Request,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<(), UpdateCheckError> {
    ensure_active(cancel, deadline)?;
    let mut status = 0u32;
    let mut status_len = u32::try_from(size_of::<u32>()).unwrap_or(4);
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&raw mut status).cast::<c_void>(),
            &raw mut status_len,
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(network_error(NetworkStage::QueryHeaders, cancel, deadline));
    }
    ensure_active(cancel, deadline)?;
    if status == 200 {
        Ok(())
    } else {
        Err(UpdateCheckError::Http(status))
    }
}

fn read_release_json(
    request: &Request,
    completion: &Completion,
    cancel: &CancelSignal,
    deadline: Instant,
) -> Result<String, UpdateCheckError> {
    let mut body = Vec::new();
    loop {
        set_timeouts(request.0, cancel, deadline)?;
        completion.arm();
        if unsafe { WinHttpQueryDataAvailable(request.0, ptr::null_mut()) } == 0 {
            return Err(network_error(NetworkStage::ReadResponse, cancel, deadline));
        }
        let available = completion.wait_value(
            WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE,
            cancel,
            deadline,
            NetworkStage::ReadResponse,
        )?;
        if available == 0 {
            break;
        }
        if body
            .len()
            .saturating_add(usize::try_from(available).unwrap_or(usize::MAX))
            > MAX_RESPONSE_BYTES
        {
            return Err(UpdateCheckError::ResponseTooLarge);
        }
        let to_read = usize::try_from(available)
            .unwrap_or(READ_BUFFER_BYTES)
            .min(READ_BUFFER_BYTES);
        completion.arm();
        if unsafe {
            WinHttpReadData(
                request.0,
                completion.buffer_pointer(),
                u32::try_from(to_read).unwrap_or(0),
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(network_error(NetworkStage::ReadResponse, cancel, deadline));
        }
        let read = usize::try_from(completion.wait_value(
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            cancel,
            deadline,
            NetworkStage::ReadResponse,
        )?)
        .unwrap_or(0)
        .min(to_read);
        if read == 0 {
            return Err(UpdateCheckError::Transport);
        }
        if body.len().saturating_add(read) > MAX_RESPONSE_BYTES {
            return Err(UpdateCheckError::ResponseTooLarge);
        }
        body.extend_from_slice(completion.read_bytes(read));
    }
    String::from_utf8(body).map_err(|_| UpdateCheckError::InvalidUtf8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NetworkStage {
    Open,
    ConfigureTimeouts,
    Connect,
    OpenRequest,
    ConfigureRequest,
    SendRequest,
    ReceiveResponse,
    QueryHeaders,
    ReadResponse,
}

#[derive(Debug)]
pub(crate) enum UpdateCheckError {
    Network {
        stage: NetworkStage,
        code: Option<u32>,
        detail: String,
    },
    Timeout,
    Cancelled,
    Transport,
    Http(u32),
    ResponseTooLarge,
    InvalidUtf8,
    Update(UpdateError),
}

impl UpdateCheckError {
    #[allow(
        clippy::too_many_lines,
        reason = "All five translations stay adjacent to their error cases for review"
    )]
    pub(crate) fn localized(&self, lang: Lang) -> String {
        match self {
            Self::Network {
                stage,
                code,
                detail,
            } => phrase(
                lang,
                "无法连接更新服务器（{stage}，错误代码 {code}）：{detail}",
                "無法連線至更新伺服器（{stage}，錯誤代碼 {code}）：{detail}",
                "Could not reach the update server ({stage}, error {code}): {detail}",
                "更新サーバーに接続できません（{stage}、エラー {code}）：{detail}",
                "업데이트 서버에 연결하지 못했습니다({stage}, 오류 {code}): {detail}",
            )
            .replace("{stage}", network_stage_text(*stage, lang))
            .replace(
                "{code}",
                &code.map_or_else(|| "-".to_owned(), |value| value.to_string()),
            )
            .replace("{detail}", detail),
            Self::Timeout => phrase(
                lang,
                "检查更新超时（15 秒），请检查网络连接后重试。",
                "檢查更新逾時（15 秒），請檢查網路連線後重試。",
                "The update check timed out after 15 seconds. Check your connection and try again.",
                "更新確認が 15 秒以内に完了しませんでした。ネットワーク接続を確認して再試行してください。",
                "업데이트 확인이 15초 안에 완료되지 않았습니다. 네트워크 연결을 확인한 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Cancelled => phrase(
                lang,
                "已取消检查更新。",
                "已取消檢查更新。",
                "The update check was cancelled.",
                "更新確認をキャンセルしました。",
                "업데이트 확인을 취소했습니다.",
            )
            .to_owned(),
            Self::Transport => phrase(
                lang,
                "无法完成更新检查，请稍后重试。",
                "無法完成更新檢查，請稍後重試。",
                "The update check could not be completed. Try again later.",
                "更新確認を完了できませんでした。しばらくしてから再試行してください。",
                "업데이트 확인을 완료하지 못했습니다. 잠시 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Http(403) => phrase(
                lang,
                "GitHub 拒绝了更新检查（HTTP 403），可能已达到 API 请求次数限制。",
                "GitHub 拒絕了更新檢查（HTTP 403），可能已達到 API 要求次數限制。",
                "GitHub denied the update check (HTTP 403). The API rate limit may have been reached.",
                "GitHub が更新確認を拒否しました（HTTP 403）。API の利用回数制限に達した可能性があります。",
                "GitHub에서 업데이트 확인을 거부했습니다(HTTP 403). API 요청 한도에 도달했을 수 있습니다.",
            )
            .to_owned(),
            Self::Http(429) => phrase(
                lang,
                "GitHub 限制了请求频率（HTTP 429），请稍后重试。",
                "GitHub 限制了要求頻率（HTTP 429），請稍後重試。",
                "GitHub rate-limited the request (HTTP 429). Try again later.",
                "GitHub によるリクエスト頻度の制限を受けました（HTTP 429）。しばらくしてから再試行してください。",
                "GitHub에서 요청 빈도를 제한했습니다(HTTP 429). 잠시 후 다시 시도하세요.",
            )
            .to_owned(),
            Self::Http(status) => phrase(
                lang,
                "更新服务器返回了 HTTP {status}。",
                "更新伺服器傳回了 HTTP {status}。",
                "The release API returned HTTP {status}.",
                "リリース API が HTTP {status} を返しました。",
                "릴리스 API가 HTTP {status} 응답을 반환했습니다.",
            )
            .replace("{status}", &status.to_string()),
            Self::ResponseTooLarge => phrase(
                lang,
                "更新信息超过 1 MiB，无法显示。",
                "更新資訊超過 1 MiB，無法顯示。",
                "The release information exceeds 1 MiB and cannot be displayed.",
                "更新情報が 1 MiB を超えているため表示できません。",
                "업데이트 정보가 1 MiB를 초과하여 표시할 수 없습니다.",
            )
            .to_owned(),
            Self::InvalidUtf8 => phrase(
                lang,
                "更新服务器返回了无法识别的文本。",
                "更新伺服器傳回了無法識別的文字。",
                "The release API returned text that is not valid UTF-8.",
                "リリース API から読み取れない文字列が返されました。",
                "릴리스 API가 올바르지 않은 UTF-8 텍스트를 반환했습니다.",
            )
            .to_owned(),
            Self::Update(error) => match error {
                UpdateError::InvalidCurrentVersion => phrase(
                    lang,
                    "当前应用版本号无效。",
                    "目前應用程式版本號無效。",
                    "The current application version is invalid.",
                    "現在のアプリのバージョンが無効です。",
                    "현재 앱 버전이 올바르지 않습니다.",
                ),
                UpdateError::InvalidResponse => phrase(
                    lang,
                    "更新服务器返回的数据无效。",
                    "更新伺服器傳回的資料無效。",
                    "The release API returned invalid data.",
                    "リリース API から無効なデータが返されました。",
                    "릴리스 API가 올바르지 않은 데이터를 반환했습니다.",
                ),
                UpdateError::InvalidReleaseVersion => phrase(
                    lang,
                    "更新服务器返回的版本号无效。",
                    "更新伺服器傳回的版本號無效。",
                    "The release API returned an invalid version.",
                    "リリース API から無効なバージョンが返されました。",
                    "릴리스 API가 올바르지 않은 버전을 반환했습니다.",
                ),
                UpdateError::InvalidAsset => phrase(
                    lang,
                    "更新下载地址无效或不唯一。",
                    "更新下載位址無效或不唯一。",
                    "The update download address is invalid or ambiguous.",
                    "更新のダウンロード先が無効、または一意に特定できません。",
                    "업데이트 다운로드 주소가 올바르지 않거나 하나로 특정되지 않습니다.",
                ),
            }
            .to_owned(),
        }
    }
}

impl fmt::Display for UpdateCheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.localized(Lang::En))
    }
}

fn network_stage_text(stage: NetworkStage, lang: Lang) -> &'static str {
    match stage {
        NetworkStage::Open => phrase(
            lang,
            "打开会话",
            "開啟工作階段",
            "open session",
            "セッションを開く",
            "세션 열기",
        ),
        NetworkStage::ConfigureTimeouts => phrase(
            lang,
            "设置超时",
            "設定逾時",
            "set timeout",
            "タイムアウト設定",
            "시간 제한 설정",
        ),
        NetworkStage::Connect => phrase(lang, "建立连接", "建立連線", "connect", "接続", "연결"),
        NetworkStage::OpenRequest => phrase(
            lang,
            "创建请求",
            "建立要求",
            "create request",
            "要求を作成",
            "요청 생성",
        ),
        NetworkStage::ConfigureRequest => phrase(
            lang,
            "配置请求",
            "設定要求",
            "configure request",
            "要求を設定",
            "요청 설정",
        ),
        NetworkStage::SendRequest => phrase(
            lang,
            "发送请求",
            "傳送要求",
            "send request",
            "要求を送信",
            "요청 전송",
        ),
        NetworkStage::ReceiveResponse => phrase(
            lang,
            "等待响应",
            "等候回應",
            "receive response",
            "応答を待機",
            "응답 대기",
        ),
        NetworkStage::QueryHeaders => phrase(
            lang,
            "读取响应头",
            "讀取回應標頭",
            "read response headers",
            "応答ヘッダーを読み取り",
            "응답 헤더 읽기",
        ),
        NetworkStage::ReadResponse => phrase(
            lang,
            "读取响应",
            "讀取回應",
            "read response",
            "応答を読み取り",
            "응답 읽기",
        ),
    }
}

fn phrase(
    lang: Lang,
    zh: &'static str,
    zh_hant: &'static str,
    en: &'static str,
    ja: &'static str,
    ko: &'static str,
) -> &'static str {
    match lang {
        Lang::Zh => zh,
        Lang::ZhHant => zh_hant,
        Lang::En => en,
        Lang::Ja => ja,
        Lang::Ko => ko,
    }
}

fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "E_RELEASE_URL_SCHEME".to_owned())?;
    let (authority, path) = rest
        .find('/')
        .map_or((rest, "/"), |index| (&rest[..index], &rest[index..]));
    if authority.is_empty() || authority.contains('@') || authority.contains('[') {
        return Err("E_RELEASE_URL_AUTHORITY".into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            (
                host,
                port.parse::<u16>()
                    .map_err(|_| "E_RELEASE_URL_PORT".to_owned())?,
            )
        }
        Some(_) => return Err("E_RELEASE_URL_PORT".into()),
        None => (authority, 443),
    };
    if host.is_empty() {
        return Err("E_RELEASE_URL_HOST".into());
    }
    Ok((host.to_owned(), port, path.to_owned()))
}

/// GitHub release bodies are Markdown. Convert the common formatting to
/// display text before handing it to Slint, and strip HTML/control characters
/// so release text cannot masquerade as formatted or direction-overriding UI.
fn release_notes(response_json: &str) -> String {
    let body = serde_json::from_str::<serde_json::Value>(response_json)
        .ok()
        .and_then(|value| {
            value
                .get("body")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    markdown_to_plain_text(&body)
}

// Render the release body in a plain selectable field. Preserve paths, URLs
// and inline code verbatim, and normalize the common GitHub heading/list syntax.
fn markdown_to_plain_text(markdown: &str) -> String {
    let mut output = Vec::new();
    for line in markdown.lines() {
        let line = line.trim_end();
        let heading = line.trim_start_matches('#');
        if heading.len() != line.len() && heading.starts_with(' ') {
            output.push(heading.trim_start().to_owned());
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            output.push(format!("• {item}"));
        } else {
            output.push(line.to_owned());
        }
    }
    clean_plain_text(&output.join("\n"))
}

fn clean_plain_text(text: &str) -> String {
    text.chars()
        .filter(|character| {
            matches!(*character, '\n' | '\t')
                || (!character.is_control()
                    && !matches!(
                        *character,
                        '\u{200e}'
                            | '\u{200f}'
                            | '\u{202a}'..='\u{202e}'
                            | '\u{2066}'..='\u{2069}'
                    ))
        })
        .collect::<String>()
        .replace('\t', "    ")
        .trim_end()
        .to_owned()
}

fn wide(value: &str) -> Vec<u16> {
    crate::native::wide(value)
}

struct Completion {
    event: Event,
    status: AtomicU32,
    error: AtomicU32,
    value: AtomicU32,
    // WinHttpReadData may still write this buffer after cancellation returns.
    // The callback context keeps the allocation alive through HANDLE_CLOSING.
    buffer: UnsafeCell<[u8; READ_BUFFER_BYTES]>,
}

// The private control flow performs one WinHTTP operation at a time. The
// callback publishes completion with release ordering before the waiter reads
// the buffer, and any cancelled read keeps the allocation alive until closing.
unsafe impl Sync for Completion {}

impl Completion {
    fn new(cancel: &CancelSignal, deadline: Instant) -> Result<Self, UpdateCheckError> {
        ensure_active(cancel, deadline)?;
        let event = Event(unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) });
        if event.0.is_null() {
            return Err(network_error(
                NetworkStage::ConfigureRequest,
                cancel,
                deadline,
            ));
        }
        Ok(Self {
            event,
            status: AtomicU32::new(0),
            error: AtomicU32::new(0),
            value: AtomicU32::new(0),
            buffer: UnsafeCell::new([0; READ_BUFFER_BYTES]),
        })
    }

    fn buffer_pointer(&self) -> *mut c_void {
        self.buffer.get().cast()
    }

    fn read_bytes(&self, length: usize) -> &[u8] {
        debug_assert!(length <= READ_BUFFER_BYTES);
        // SAFETY: wait_value acquired READ_COMPLETE before this call, and no
        // WinHTTP read is started again until the returned slice is consumed.
        let buffer = unsafe { &*self.buffer.get() };
        &buffer[..length]
    }

    fn arm(&self) {
        self.status.store(0, Ordering::Relaxed);
        self.error.store(0, Ordering::Relaxed);
        self.value.store(0, Ordering::Relaxed);
        unsafe {
            ResetEvent(self.event.0);
        }
    }

    fn wait(
        &self,
        expected: u32,
        cancel: &CancelSignal,
        deadline: Instant,
        stage: NetworkStage,
    ) -> Result<(), UpdateCheckError> {
        self.wait_value(expected, cancel, deadline, stage)
            .map(|_| ())
    }

    fn wait_value(
        &self,
        expected: u32,
        cancel: &CancelSignal,
        deadline: Instant,
        stage: NetworkStage,
    ) -> Result<u32, UpdateCheckError> {
        loop {
            ensure_active(cancel, deadline)?;
            let remaining = deadline.saturating_duration_since(Instant::now());
            let timeout = u32::try_from(remaining.as_millis().max(1)).unwrap_or(u32::MAX);
            let handles = [self.event.0, cancel.event()];
            let result = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout) };
            if result == WAIT_CANCELLED {
                return Err(UpdateCheckError::Cancelled);
            }
            if result == WAIT_OBJECT_0 {
                ensure_active(cancel, deadline)?;
                let status = self.status.load(Ordering::Acquire);
                if status == expected {
                    return Ok(self.value.load(Ordering::Acquire));
                }
                if status == WINHTTP_CALLBACK_STATUS_REQUEST_ERROR {
                    let code = self.error.load(Ordering::Relaxed);
                    let code = i32::try_from(code).unwrap_or(-1);
                    return Err(network_error_code(stage, cancel, deadline, code));
                }
                return Err(UpdateCheckError::Transport);
            }
            if result != WAIT_TIMEOUT {
                return Err(network_error(stage, cancel, deadline));
            }
        }
    }
}

struct Event(*mut c_void);

// Win32 handles can be released from the WinHTTP teardown thread.
unsafe impl Send for Event {}

impl Drop for Event {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[repr(C)]
struct WinHttpAsyncResult {
    api: usize,
    error: u32,
}

type WinHttpStatusCallback =
    unsafe extern "system" fn(HInternet, *mut c_void, u32, *mut c_void, u32);

unsafe extern "system" fn http_status_callback(
    _handle: HInternet,
    context: *mut c_void,
    status: u32,
    info: *mut c_void,
    info_length: u32,
) {
    if context.is_null() {
        return;
    }
    if status == WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING {
        // Release the strong reference reserved for the request context.
        unsafe {
            drop(Arc::from_raw(context.cast::<Completion>()));
        }
        return;
    }
    let completion = unsafe { &*context.cast::<Completion>() };
    let mut published_status = status;
    match status {
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            let mut code = 0_u32;
            if !info.is_null()
                && usize::try_from(info_length).unwrap_or(0) >= mem::size_of::<WinHttpAsyncResult>()
            {
                code = unsafe { info.cast::<WinHttpAsyncResult>().read_unaligned().error };
            }
            completion.error.store(code, Ordering::Relaxed);
        }
        WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE => {
            let value = if info.is_null()
                || usize::try_from(info_length).unwrap_or(0) < mem::size_of::<u32>()
            {
                0
            } else {
                unsafe { info.cast::<u32>().read_unaligned() }
            };
            completion.value.store(value, Ordering::Relaxed);
        }
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE => {
            let length = usize::try_from(info_length).unwrap_or(usize::MAX);
            if length == 0 {
                completion.value.store(0, Ordering::Relaxed);
            } else if length <= READ_BUFFER_BYTES && info == completion.buffer_pointer() {
                completion
                    .value
                    .store(u32::try_from(length).unwrap_or(0), Ordering::Relaxed);
            } else {
                completion
                    .error
                    .store(ERROR_INVALID_DATA, Ordering::Relaxed);
                published_status = WINHTTP_CALLBACK_STATUS_REQUEST_ERROR;
            }
        }
        _ => {}
    }
    completion.status.store(published_status, Ordering::Release);
    unsafe {
        SetEvent(completion.event.0);
    }
}

struct Session(*mut c_void);
impl Drop for Session {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct Connect(*mut c_void);
impl Drop for Connect {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct Request(*mut c_void);
impl Drop for Request {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

type HInternet = *mut c_void;

#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access_type: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> HInternet;
    fn WinHttpConnect(
        session: HInternet,
        server: *const u16,
        port: u16,
        reserved: u32,
    ) -> HInternet;
    fn WinHttpOpenRequest(
        connect: HInternet,
        verb: *const u16,
        object: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept_types: *const *const u16,
        flags: u32,
    ) -> HInternet;
    fn WinHttpSendRequest(
        request: HInternet,
        headers: *const u16,
        headers_length: u32,
        optional: *mut c_void,
        optional_length: u32,
        total_length: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: HInternet, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: HInternet,
        info_level: u32,
        name: *const u16,
        buffer: *mut c_void,
        buffer_length: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(
        request: HInternet,
        buffer: *mut c_void,
        bytes_to_read: u32,
        bytes_read: *mut u32,
    ) -> i32;
    fn WinHttpSetTimeouts(
        session: HInternet,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: HInternet, option: u32, buffer: *const c_void, length: u32) -> i32;
    fn WinHttpCloseHandle(handle: HInternet) -> i32;
    fn WinHttpSetStatusCallback(
        handle: HInternet,
        callback: Option<WinHttpStatusCallback>,
        notification_flags: u32,
        reserved: usize,
    ) -> usize;
    fn WinHttpQueryDataAvailable(request: HInternet, bytes_available: *mut u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateEventW(
        attributes: *const c_void,
        manual_reset: i32,
        initial_state: i32,
        name: *const u16,
    ) -> *mut c_void;
    fn ResetEvent(event: *mut c_void) -> i32;
    fn SetEvent(event: *mut c_void) -> i32;
    fn WaitForMultipleObjects(
        handle_count: u32,
        handles: *const *mut c_void,
        wait_all: i32,
        milliseconds: u32,
    ) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
    fn FormatMessageW(
        flags: u32,
        source: *const c_void,
        message_id: u32,
        language_id: u32,
        buffer: *mut u16,
        size: u32,
        arguments: *const *mut c_void,
    ) -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn release_url_parser_only_accepts_https() {
        assert!(parse_https_url("http://example.com/releases").is_err());
        assert_eq!(
            parse_https_url("https://api.github.com/repos/a/b/releases").unwrap(),
            ("api.github.com".into(), 443, "/repos/a/b/releases".into())
        );
        assert_eq!(
            parse_https_url("https://example.com:444/releases")
                .unwrap()
                .1,
            444
        );
        assert!(parse_https_url("https://user@example.com/releases").is_err());
    }

    #[test]
    fn a_cancelled_or_expired_check_exits_before_network_setup() {
        let cancelled = CancelSignal::new().unwrap();
        cancelled.cancel();
        assert!(matches!(
            check_with_timeout(&cancelled, CHECK_TIMEOUT),
            Err(UpdateCheckError::Cancelled)
        ));
        let active = CancelSignal::new().unwrap();
        assert!(matches!(
            check_with_timeout(&active, Duration::ZERO),
            Err(UpdateCheckError::Timeout)
        ));
    }

    #[test]
    fn configured_response_timeout_never_exceeds_remaining_budget() {
        let active = CancelSignal::new().unwrap();
        let short = Instant::now() + Duration::from_millis(250);
        let timeout = remaining_timeout_ms(&active, short).unwrap();
        assert!((1..=250).contains(&timeout));
        let long = Instant::now() + Duration::from_secs(60);
        assert_eq!(
            remaining_timeout_ms(&active, long).unwrap(),
            i32::try_from(CHECK_TIMEOUT.as_millis()).unwrap()
        );
        assert!(matches!(
            remaining_timeout_ms(&active, Instant::now()),
            Err(UpdateCheckError::Timeout)
        ));
        for timeout in [2, 3, 100, 15_000] {
            let (resolve, connect) = split_connect_timeout(timeout);
            assert_eq!(resolve + connect, timeout);
            assert!(resolve > 0 && connect > 0);
        }
    }

    #[test]
    fn cancellation_interrupts_an_async_wait_before_the_deadline() {
        let cancel = CancelSignal::new().unwrap();
        let completion = Completion::new(&cancel, Instant::now() + Duration::from_secs(5)).unwrap();
        let flag = cancel.clone();
        let signal = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(25));
            flag.cancel();
        });
        completion.arm();
        let started = Instant::now();
        let result = completion.wait(
            WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE,
            &cancel,
            Instant::now() + Duration::from_secs(5),
            NetworkStage::ReceiveResponse,
        );
        signal.join().unwrap();
        assert!(matches!(result, Err(UpdateCheckError::Cancelled)));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn async_callback_publishes_request_errors_before_waking_the_waiter() {
        let cancel = CancelSignal::new().unwrap();
        let completion = Completion::new(&cancel, Instant::now() + Duration::from_secs(2)).unwrap();
        completion.arm();
        let mut failure = WinHttpAsyncResult {
            api: 3,
            error: u32::try_from(ERROR_WINHTTP_TIMEOUT).unwrap(),
        };
        let context = ptr::from_mut(&mut failure).cast::<c_void>();
        unsafe {
            http_status_callback(
                ptr::null_mut(),
                ptr::from_ref(&completion).cast_mut().cast(),
                WINHTTP_CALLBACK_STATUS_REQUEST_ERROR,
                context,
                u32::try_from(size_of::<WinHttpAsyncResult>()).unwrap(),
            );
        }
        let result = completion.wait(
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            &cancel,
            Instant::now() + Duration::from_secs(2),
            NetworkStage::ReadResponse,
        );
        assert!(matches!(result, Err(UpdateCheckError::Timeout)));
    }

    #[test]
    fn handle_closing_releases_the_owned_callback_context() {
        let completion = Arc::new(
            Completion::new(
                &CancelSignal::new().unwrap(),
                Instant::now() + Duration::from_secs(2),
            )
            .unwrap(),
        );
        let raw = Arc::as_ptr(&completion);
        unsafe {
            Arc::increment_strong_count(raw);
            http_status_callback(
                ptr::null_mut(),
                raw.cast_mut().cast(),
                WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING,
                ptr::null_mut(),
                0,
            );
        }
        assert_eq!(Arc::strong_count(&completion), 1);
    }

    #[test]
    fn read_completion_reports_payload_length_and_rejects_foreign_buffers() {
        let cancel = CancelSignal::new().unwrap();
        let completion = Completion::new(&cancel, Instant::now() + Duration::from_secs(2)).unwrap();
        let mut payload = [9_u8, 0, 0, 0, 7, 8];
        completion.arm();
        unsafe {
            http_status_callback(
                ptr::null_mut(),
                ptr::from_ref(&completion).cast_mut().cast(),
                WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
                payload.as_mut_ptr().cast(),
                u32::try_from(payload.len()).unwrap(),
            );
        }
        let result = completion.wait_value(
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            &cancel,
            Instant::now() + Duration::from_secs(2),
            NetworkStage::ReadResponse,
        );
        assert!(matches!(
            result,
            Err(UpdateCheckError::Network { code: Some(13), .. })
        ));

        completion.arm();
        let buffer = completion.buffer_pointer().cast::<u8>();
        unsafe {
            ptr::copy_nonoverlapping(payload.as_ptr(), buffer, payload.len());
            http_status_callback(
                ptr::null_mut(),
                ptr::from_ref(&completion).cast_mut().cast(),
                WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
                buffer.cast(),
                u32::try_from(payload.len()).unwrap(),
            );
        }
        assert_eq!(
            completion
                .wait_value(
                    WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
                    &cancel,
                    Instant::now() + Duration::from_secs(2),
                    NetworkStage::ReadResponse,
                )
                .unwrap(),
            u32::try_from(payload.len()).unwrap()
        );
        assert_eq!(completion.read_bytes(payload.len()), payload);
    }

    #[test]
    fn winhttp_errors_use_the_winhttp_message_table() {
        let detail = network_error_detail(ERROR_WINHTTP_TIMEOUT);
        assert!(detail.starts_with("12002: "));
        assert!(detail.len() > "12002: ".len());
        assert_ne!(
            detail,
            std::io::Error::from_raw_os_error(ERROR_WINHTTP_TIMEOUT).to_string()
        );
    }

    #[test]
    fn github_http_rate_limit_and_timeout_errors_are_localized() {
        let errors = [
            UpdateCheckError::Http(403),
            UpdateCheckError::Http(429),
            UpdateCheckError::Http(503),
            UpdateCheckError::Timeout,
            UpdateCheckError::Cancelled,
            UpdateCheckError::ResponseTooLarge,
            UpdateCheckError::InvalidUtf8,
            UpdateCheckError::Update(UpdateError::InvalidAsset),
        ];
        for error in errors {
            for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
                let message = error.localized(lang);
                assert_ne!(message.trim(), "");
            }
        }
        let rate = UpdateCheckError::Http(429).localized(Lang::En);
        assert!(rate.contains("429"));
        assert!(rate.contains("rate-limited"));
        assert!(
            UpdateCheckError::Http(403)
                .localized(Lang::Ko)
                .contains("HTTP 403 응답")
        );
        assert!(
            UpdateCheckError::Cancelled
                .localized(Lang::Ja)
                .contains("キャンセル")
        );
    }

    #[test]
    fn release_notes_are_extracted_from_json_and_rendered_as_plain_text() {
        let body = "## Changes\r\n- Fixed display\r\n\nlet foo_bar = 1;\nNext <value>\n";
        let response = json!({
            "tag_name": "v9.0",
            "draft": false,
            "prerelease": false,
            "assets": [],
            "body": body
        })
        .to_string();
        assert_eq!(
            release_notes(&response),
            "Changes\n• Fixed display\n\nlet foo_bar = 1;\nNext <value>"
        );
        assert_eq!(release_notes(r#"{"body":null}"#), "");
        assert_eq!(release_notes("not json"), "");
    }

    #[test]
    fn plain_text_removes_controls_and_direction_overrides() {
        let text = markdown_to_plain_text("# Title\n* foo_bar\u{202e}\u{0007}");
        assert_eq!(text, "Title\n• foo_bar");
        assert!(!text.contains('\u{202e}'));
    }
}
