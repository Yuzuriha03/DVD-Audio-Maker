use std::{
    ffi::c_void,
    fmt, ptr,
    sync::atomic::{AtomicBool, Ordering},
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
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
pub(crate) const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
const PRODUCT_VERSION: &str = env!("DVDA_DESKTOP_PRODUCT_VERSION");

pub(crate) fn update_version() -> &'static str {
    PRODUCT_VERSION.trim().trim_start_matches(['v', 'V'])
}

pub(crate) fn display_version() -> String {
    format!("v{}", update_version())
}

/// Check GitHub for a newer stable Windows release. Every network operation
/// shares one fifteen-second deadline, and the cancellation flag is checked
/// around each blocking stage and each response chunk.
pub(crate) fn check(cancel: &AtomicBool) -> Result<Option<(Update, String)>, UpdateCheckError> {
    check_with_timeout(cancel, CHECK_TIMEOUT)
}

fn check_with_timeout(
    cancel: &AtomicBool,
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
            0,
        )
    });
    if session.0.is_null() {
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
    set_timeouts(request.0, cancel, deadline)?;
    let headers = wide("Accept: application/vnd.github+json\r\n");
    ensure_active(cancel, deadline)?;
    if unsafe {
        WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            ptr::null_mut(),
            0,
            0,
            0,
        )
    } == 0
    {
        return Err(network_error(NetworkStage::SendRequest, cancel, deadline));
    }
    ensure_active(cancel, deadline)?;
    set_timeouts(request.0, cancel, deadline)?;
    if unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) } == 0 {
        return Err(network_error(
            NetworkStage::ReceiveResponse,
            cancel,
            deadline,
        ));
    }
    ensure_active(cancel, deadline)?;
    require_http_ok(&request, cancel, deadline)?;
    let response = read_release_json(&request, cancel, deadline)?;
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
    cancel: &AtomicBool,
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
    cancel: &AtomicBool,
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

/// Name resolution and connection each have their own WinHTTP timeout. Split
/// the remaining budget so their sum cannot exceed the overall deadline.
fn split_connect_timeout(timeout_ms: i32) -> (i32, i32) {
    if timeout_ms <= 1 {
        return (1, 1);
    }
    let resolve = timeout_ms / 2;
    (resolve, timeout_ms - resolve)
}

fn remaining_timeout_ms(cancel: &AtomicBool, deadline: Instant) -> Result<i32, UpdateCheckError> {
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

fn ensure_active(cancel: &AtomicBool, deadline: Instant) -> Result<(), UpdateCheckError> {
    if cancel.load(Ordering::Acquire) {
        return Err(UpdateCheckError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(UpdateCheckError::Timeout);
    }
    Ok(())
}

fn network_error(stage: NetworkStage, cancel: &AtomicBool, deadline: Instant) -> UpdateCheckError {
    if cancel.load(Ordering::Acquire) {
        return UpdateCheckError::Cancelled;
    }
    let error = std::io::Error::last_os_error();
    if Instant::now() >= deadline || error.raw_os_error() == Some(ERROR_WINHTTP_TIMEOUT) {
        return UpdateCheckError::Timeout;
    }
    UpdateCheckError::Network {
        stage,
        code: error
            .raw_os_error()
            .and_then(|code| u32::try_from(code).ok()),
        detail: error.to_string(),
    }
}

fn require_http_ok(
    request: &Request,
    cancel: &AtomicBool,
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
    cancel: &AtomicBool,
    deadline: Instant,
) -> Result<String, UpdateCheckError> {
    let mut body = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        set_timeouts(request.0, cancel, deadline)?;
        let mut read = 0u32;
        if unsafe {
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast::<c_void>(),
                u32::try_from(chunk.len()).unwrap_or(0),
                &raw mut read,
            )
        } == 0
        {
            return Err(network_error(NetworkStage::ReadResponse, cancel, deadline));
        }
        ensure_active(cancel, deadline)?;
        let read = usize::try_from(read).unwrap_or(0);
        if read == 0 {
            break;
        }
        if body.len().saturating_add(read) > MAX_RESPONSE_BYTES {
            return Err(UpdateCheckError::ResponseTooLarge);
        }
        body.extend_from_slice(&chunk[..read]);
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
                "릴리스 API가 HTTP {status}를 반환했습니다.",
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
        let cancelled = AtomicBool::new(true);
        assert!(matches!(
            check_with_timeout(&cancelled, CHECK_TIMEOUT),
            Err(UpdateCheckError::Cancelled)
        ));
        let active = AtomicBool::new(false);
        assert!(matches!(
            check_with_timeout(&active, Duration::ZERO),
            Err(UpdateCheckError::Timeout)
        ));
    }

    #[test]
    fn configured_response_timeout_never_exceeds_remaining_budget() {
        let active = AtomicBool::new(false);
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
                assert!(!message.trim().is_empty());
            }
        }
        let rate = UpdateCheckError::Http(429).localized(Lang::En);
        assert!(rate.contains("429"));
        assert!(rate.contains("rate-limited"));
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
