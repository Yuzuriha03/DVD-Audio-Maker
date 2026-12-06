use std::{
    ffi::c_void,
    fmt, ptr,
    time::{Duration, Instant},
};

use dvda_core::updates::{Platform, RELEASE_API_URL, Update, select_update};

const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
const WINHTTP_OPTION_DISABLE_FEATURE: u32 = 63;
const WINHTTP_DISABLE_REDIRECTS: u32 = 2;
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const NETWORK_TIMEOUT_MS: i32 = 15_000;
const PRODUCT_VERSION: &str = env!("DVDA_DESKTOP_PRODUCT_VERSION");

pub(crate) fn update_version() -> &'static str {
    PRODUCT_VERSION.trim().trim_start_matches(['v', 'V'])
}

pub(crate) fn display_version() -> String {
    format!("v{}", update_version())
}

pub(crate) fn check() -> Result<Option<Update>, UpdateCheckError> {
    check_blocking()
}

#[derive(Debug)]
pub(crate) enum UpdateCheckError {
    Network(String),
    Transport(String),
    Http(u32),
    ResponseTooLarge,
    InvalidUtf8,
    Update(dvda_core::updates::UpdateError),
}

impl UpdateCheckError {
    pub(crate) fn is_network(&self) -> bool {
        matches!(self, Self::Network(_))
    }
}

impl fmt::Display for UpdateCheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(message) | Self::Transport(message) => formatter.write_str(message),
            Self::Http(status) => write!(formatter, "release API returned HTTP {status}"),
            Self::ResponseTooLarge => formatter.write_str("release API response exceeds 1 MiB"),
            Self::InvalidUtf8 => formatter.write_str("release API response is not UTF-8"),
            Self::Update(error) => write!(formatter, "{error}"),
        }
    }
}

fn check_blocking() -> Result<Option<Update>, UpdateCheckError> {
    let (host, port, path) =
        parse_https_url(RELEASE_API_URL).map_err(UpdateCheckError::Transport)?;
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
        return Err(UpdateCheckError::Network(last_error("WinHttpOpen")));
    }
    if unsafe {
        WinHttpSetTimeouts(
            session.0,
            NETWORK_TIMEOUT_MS,
            NETWORK_TIMEOUT_MS,
            NETWORK_TIMEOUT_MS,
            NETWORK_TIMEOUT_MS,
        )
    } == 0
    {
        return Err(UpdateCheckError::Network(last_error("WinHttpSetTimeouts")));
    }
    let host = wide(&host);
    let connect = Connect(unsafe { WinHttpConnect(session.0, host.as_ptr(), port, 0) });
    if connect.0.is_null() {
        return Err(UpdateCheckError::Network(last_error("WinHttpConnect")));
    }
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
        return Err(UpdateCheckError::Network(last_error("WinHttpOpenRequest")));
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
        return Err(UpdateCheckError::Transport(last_error("WinHttpSetOption")));
    }
    let headers = wide("Accept: application/vnd.github+json\r\n");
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
        return Err(UpdateCheckError::Network(last_error("WinHttpSendRequest")));
    }
    if unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) } == 0 {
        return Err(UpdateCheckError::Network(last_error(
            "WinHttpReceiveResponse",
        )));
    }
    require_http_ok(&request)?;
    let response = read_release_json(&request)?;
    let platform = if cfg!(target_arch = "aarch64") {
        Platform::WindowsArm64
    } else {
        Platform::WindowsX64
    };
    select_update(update_version(), &response, platform).map_err(UpdateCheckError::Update)
}

fn require_http_ok(request: &Request) -> Result<(), UpdateCheckError> {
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
        return Err(UpdateCheckError::Transport(last_error(
            "WinHttpQueryHeaders",
        )));
    }
    if status == 200 {
        Ok(())
    } else {
        Err(UpdateCheckError::Http(status))
    }
}

fn read_release_json(request: &Request) -> Result<String, UpdateCheckError> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let timeout = || UpdateCheckError::Network("release API response timed out".into());
    let mut body = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(timeout());
        }
        let receive_timeout =
            i32::try_from(remaining.as_millis().max(1)).unwrap_or(NETWORK_TIMEOUT_MS);
        if unsafe {
            WinHttpSetTimeouts(
                request.0,
                NETWORK_TIMEOUT_MS,
                NETWORK_TIMEOUT_MS,
                NETWORK_TIMEOUT_MS,
                receive_timeout,
            )
        } == 0
        {
            return Err(UpdateCheckError::Network(last_error("WinHttpSetTimeouts")));
        }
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
            return Err(UpdateCheckError::Network(last_error("WinHttpReadData")));
        }
        if Instant::now() >= deadline {
            return Err(timeout());
        }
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

fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Release API URL must use HTTPS".to_owned())?;
    let (authority, path) = rest
        .find('/')
        .map_or((rest, "/"), |index| (&rest[..index], &rest[index..]));
    if authority.is_empty() || authority.contains('@') || authority.contains('[') {
        return Err("Release API URL has an unsupported authority".into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            (
                host,
                port.parse::<u16>()
                    .map_err(|_| "Release API URL has an invalid port".to_owned())?,
            )
        }
        Some(_) => return Err("Release API URL has an invalid port".into()),
        None => (authority, 443),
    };
    if host.is_empty() {
        return Err("Release API URL has no host".into());
    }
    Ok((host.to_owned(), port, path.to_owned()))
}

fn last_error(operation: &str) -> String {
    format!("{operation}: {}", std::io::Error::last_os_error())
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
}
