//! Shared version and release-asset selection for the desktop and mobile apps.
//!
//! The hosts fetch the same HTTPS endpoint with their platform transport. This
//! module decides whether to offer an update and never downloads or opens files.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt;

pub const RELEASE_API_URL: &str =
    "https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest";

pub const RELEASE_API_URLS: &[&str] = &[
    RELEASE_API_URL,
    "https://gh-proxy.com/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest",
    "https://gh-proxy.org/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest",
    "https://dvda.maphymistry.com/releases/latest",
];

pub const GITHUB_DOWNLOAD_ROOT: &str =
    "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/";
pub const GH_PROXY_COM_DOWNLOAD_ROOT: &str =
    "https://gh-proxy.com/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/";
pub const GH_PROXY_ORG_DOWNLOAD_ROOT: &str =
    "https://gh-proxy.org/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/";
pub const FALLBACK_DOWNLOAD_ROOT: &str = "https://dvda.maphymistry.com/releases/download/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    WindowsX64,
    WindowsArm64,
    AndroidArm64,
}

impl Platform {
    const fn asset_suffix(self) -> &'static str {
        match self {
            Self::WindowsX64 => "win-x64.exe",
            Self::WindowsArm64 => "win-arm64.exe",
            Self::AndroidArm64 => "android-arm64.apk",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub version: String,
    pub download_url: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
}

/// Streaming SHA-256 helper shared by the host applications without requiring
/// them to depend on `sha2` directly.
#[derive(Default)]
pub struct Sha256Hasher(Sha256);

impl Sha256Hasher {
    #[must_use]
    pub fn new() -> Self {
        Self(Sha256::new())
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    #[must_use]
    pub fn finalize_hex(self) -> String {
        let digest: [u8; 32] = self.0.finalize().into();
        lowercase_hex(&digest)
    }
}

#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256Hasher::new();
    hasher.update(bytes);
    hasher.finalize_hex()
}

fn lowercase_hex(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    output
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateError {
    InvalidCurrentVersion,
    InvalidResponse,
    InvalidReleaseVersion,
    InvalidAsset,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidCurrentVersion => "Invalid current product version",
            Self::InvalidResponse => "Invalid release response",
            Self::InvalidReleaseVersion => "Invalid release version",
            Self::InvalidAsset => "Invalid or ambiguous release download",
        })
    }
}

impl std::error::Error for UpdateError {}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
    #[serde(default)]
    body: Option<String>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    browser_download_url: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    digest: Option<String>,
}

/// Parse the release convention (e.g. v1.2) and the packaged version name
/// (e.g. 1.2.0) without treating a trailing zero as a newer release.
fn version_number(text: &str) -> Option<[u32; 3]> {
    fn component(part: &str) -> Option<u32> {
        if !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        part.parse().ok()
    }

    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let version = [
        component(parts.next()?)?,
        component(parts.next()?)?,
        component(parts.next().unwrap_or("0"))?,
    ];
    parts.next().is_none().then_some(version)
}

fn normalize_sha256_hex(value: &str) -> Option<String> {
    (value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| value.to_ascii_lowercase())
}

fn parse_asset_digest(digest: &str) -> Option<String> {
    let prefix = digest.get(..7)?;
    if !prefix.eq_ignore_ascii_case("sha256:") {
        return None;
    }
    normalize_sha256_hex(digest.get(7..)?)
}

fn strip_inline_code(cell: &str) -> &str {
    let cell = cell.trim();
    cell.strip_prefix('`')
        .and_then(|value| value.strip_suffix('`'))
        .map_or(cell, str::trim)
}

fn markdown_heading(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = line.get(level..)?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some((level, rest.trim()))
}

fn sha256_table_row(line: &str) -> Option<(&str, &str)> {
    let row = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let mut cells = row.split('|').map(str::trim);
    let filename = strip_inline_code(cells.next()?);
    let digest = strip_inline_code(cells.next()?);
    cells.next().is_none().then_some((filename, digest))
}

fn release_body_sha256(body: Option<&str>, filename: &str) -> Result<Option<String>, UpdateError> {
    let Some(body) = body else {
        return Ok(None);
    };
    let mut in_sha256_section = false;
    let mut found = None;
    for line in body.lines() {
        let line = line.trim();
        if let Some((level, title)) = markdown_heading(line) {
            in_sha256_section = level == 3 && title.eq_ignore_ascii_case("SHA-256");
            continue;
        }
        if !in_sha256_section {
            continue;
        }
        let Some((entry_filename, digest)) = sha256_table_row(line) else {
            continue;
        };
        if entry_filename != filename {
            continue;
        }
        let parsed = normalize_sha256_hex(digest).ok_or(UpdateError::InvalidAsset)?;
        if found.as_ref().is_some_and(|existing| existing != &parsed) {
            return Err(UpdateError::InvalidAsset);
        }
        found = Some(parsed);
    }
    Ok(found)
}

fn valid_update_filename(tag: &str, file: &str) -> bool {
    let prefix = format!("DVD-Audio-Maker-{tag}-");
    let Some(suffix) = file.strip_prefix(&prefix) else {
        return false;
    };
    matches!(
        suffix,
        "win-x64.exe" | "win-arm64.exe" | "android-arm64.apk"
    )
}

/// Expand a pinned release download URL into the ordered four-endpoint
/// fallback chain: GitHub, the two mirrors, then the fallback host.
#[must_use]
pub fn download_urls_for(download_url: &str) -> Option<Vec<String>> {
    let suffix = [
        GITHUB_DOWNLOAD_ROOT,
        GH_PROXY_COM_DOWNLOAD_ROOT,
        GH_PROXY_ORG_DOWNLOAD_ROOT,
        FALLBACK_DOWNLOAD_ROOT,
    ]
    .into_iter()
    .find_map(|root| download_url.strip_prefix(root))?;
    if suffix.is_empty()
        || suffix.contains(['?', '#', '\\', '@', '%'])
        || suffix
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return None;
    }
    let mut segments = suffix.split('/');
    let tag = segments.next()?;
    let file = segments.next()?;
    if tag.is_empty() || file.is_empty() || segments.next().is_some() {
        return None;
    }
    version_number(tag)?;
    if !valid_update_filename(tag, file) {
        return None;
    }
    Some(vec![
        format!("{GITHUB_DOWNLOAD_ROOT}{tag}/{file}"),
        format!("{GH_PROXY_COM_DOWNLOAD_ROOT}{tag}/{file}"),
        format!("{GH_PROXY_ORG_DOWNLOAD_ROOT}{tag}/{file}"),
        format!("{FALLBACK_DOWNLOAD_ROOT}{tag}/{file}"),
    ])
}

/// Select a newer stable release with an uploaded asset for this platform.
///
/// Returns no update for equal or older releases, drafts, previews, or a release
/// that has no uploaded package for this platform. Accept only the exact HTTPS
/// direct-download URL belonging to a pinned release host, tag and asset name,
/// and normalize it to the canonical GitHub release download URL.
///
/// # Errors
/// Returns an error for invalid current or release metadata, or an ambiguous or
/// unexpected download URL. Callers may silently ignore startup check failures.
pub fn select_update(
    current_version: &str,
    response_json: &str,
    platform: Platform,
) -> Result<Option<Update>, UpdateError> {
    let current = version_number(current_version).ok_or(UpdateError::InvalidCurrentVersion)?;
    if response_json.len() > 1024 * 1024 {
        return Err(UpdateError::InvalidResponse);
    }
    let release: Release =
        serde_json::from_str(response_json).map_err(|_| UpdateError::InvalidResponse)?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let latest = version_number(&release.tag_name).ok_or(UpdateError::InvalidReleaseVersion)?;
    if latest <= current {
        return Ok(None);
    }

    let file = format!(
        "DVD-Audio-Maker-{}-{}",
        release.tag_name,
        platform.asset_suffix()
    );
    let mut candidates = release
        .assets
        .iter()
        .filter(|asset| asset.name == file && asset.state == "uploaded");
    let Some(asset) = candidates.next() else {
        return Ok(None);
    };
    let github_url = format!("{GITHUB_DOWNLOAD_ROOT}{}/{file}", release.tag_name);
    let fallback_url = format!("{FALLBACK_DOWNLOAD_ROOT}{}/{file}", release.tag_name);
    let download_url = asset.browser_download_url.as_str();
    if (download_url != github_url.as_str() && download_url != fallback_url.as_str())
        || candidates.next().is_some()
    {
        return Err(UpdateError::InvalidAsset);
    }
    let asset_sha256 = match asset.digest.as_deref() {
        Some(digest) => Some(parse_asset_digest(digest).ok_or(UpdateError::InvalidAsset)?),
        None => None,
    };
    let body_sha256 = release_body_sha256(release.body.as_deref(), &file)?;
    let sha256 = match (asset_sha256, body_sha256) {
        (Some(asset), Some(body)) if asset != body => return Err(UpdateError::InvalidAsset),
        (Some(asset), _) => Some(asset),
        (None, Some(body)) => Some(body),
        (None, None) => None,
    };
    Ok(Some(Update {
        version: release.tag_name,
        download_url: github_url,
        size: asset.size,
        sha256,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn asset_at(root: &str, tag: &str, suffix: &str) -> Value {
        let name = format!("DVD-Audio-Maker-{tag}-{suffix}");
        json!({
            "name": name,
            "state": "uploaded",
            "browser_download_url": format!("{root}{tag}/{name}"),
        })
    }

    fn asset(tag: &str, suffix: &str) -> Value {
        asset_at(GITHUB_DOWNLOAD_ROOT, tag, suffix)
    }

    fn release(tag: &str) -> Value {
        json!({
            "tag_name": tag,
            "draft": false,
            "prerelease": false,
            "assets": [
                asset(tag, "android-arm64.apk"),
                asset(tag, "win-arm64.exe"),
                asset(tag, "win-x64.exe"),
            ],
        })
    }

    fn hex_digest(fill: u8) -> String {
        format!("{fill:02x}").repeat(32)
    }

    #[test]
    fn same_tag_does_not_offer_an_update_when_assets_were_replaced() {
        let same = release("v1.2").to_string();
        for current in ["1.2", "1.2.0", "v1.2.0", "v1.2.1"] {
            assert_eq!(
                select_update(current, &same, Platform::WindowsX64),
                Ok(None)
            );
        }
    }

    #[test]
    fn release_api_url_chain_uses_four_pinned_endpoints_in_priority_order() {
        assert_eq!(RELEASE_API_URLS.len(), 4);
        assert_eq!(
            RELEASE_API_URLS,
            &[
                "https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest",
                "https://gh-proxy.com/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest",
                "https://gh-proxy.org/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest",
                "https://dvda.maphymistry.com/releases/latest",
            ]
        );
    }

    #[test]
    fn download_urls_expand_all_pinned_roots_to_the_four_tier_chain() {
        let expected_order = [
            GITHUB_DOWNLOAD_ROOT,
            GH_PROXY_COM_DOWNLOAD_ROOT,
            GH_PROXY_ORG_DOWNLOAD_ROOT,
            FALLBACK_DOWNLOAD_ROOT,
        ];
        for suffix in ["win-x64.exe", "win-arm64.exe", "android-arm64.apk"] {
            let file = format!("DVD-Audio-Maker-v1.3-{suffix}");
            let expected = expected_order
                .iter()
                .map(|root| format!("{root}v1.3/{file}"))
                .collect::<Vec<_>>();
            for root in expected_order {
                let input = format!("{root}v1.3/{file}");
                assert_eq!(download_urls_for(&input), Some(expected.clone()));
            }
        }
    }

    #[test]
    fn download_urls_reject_untrusted_paths_hosts_and_filenames() {
        let file = "DVD-Audio-Maker-v1.3-win-x64.exe";
        let rejected = [
            format!("http://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{file}"),
            format!(
                "https://github.com.evil.invalid/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{file}"
            ),
            format!(
                "https://not-github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{file}"
            ),
            format!(
                "https://gh-proxy.com/https://github.com.evil.invalid/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{file}"
            ),
            format!("https://dvda.maphymistry.com.evil.invalid/releases/download/v1.3/{file}"),
            format!(
                "https://user@github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/{file}"
            ),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/{file}?download=1"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/{file}#fragment"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/{file}%20"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/{file}@evil"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/{file}/extra"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3//{file}"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/../v1.3/{file}"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3\\{file}"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/{file} trailing"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/DVD-Audio-Maker-v1.3-win-x86.exe"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/DVD-Audio-Maker-v1.4-win-x64.exe"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.4/DVD-Audio-Maker-v1.3-win-x64.exe"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/DVD-Audio-Maker-v1.3-win-x64.exe.exe"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1/DVD-Audio-Maker-v1-win-x64.exe"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.03/DVD-Audio-Maker-v1.03-win-x64.exe"),
            format!("{GITHUB_DOWNLOAD_ROOT}/v1.3/{file}"),
            format!("{GITHUB_DOWNLOAD_ROOT}v1.3/"),
        ];
        for input in rejected {
            assert_eq!(download_urls_for(&input), None, "input accepted: {input}");
        }
    }

    #[test]
    fn accepts_github_and_fallback_asset_urls_and_normalizes_to_github() {
        for root in [GITHUB_DOWNLOAD_ROOT, FALLBACK_DOWNLOAD_ROOT] {
            let mut candidate = release("v1.3");
            candidate["assets"] = json!([
                asset_at(root, "v1.3", "android-arm64.apk"),
                asset_at(root, "v1.3", "win-arm64.exe"),
                asset_at(root, "v1.3", "win-x64.exe"),
            ]);
            for (platform, suffix) in [
                (Platform::WindowsX64, "win-x64.exe"),
                (Platform::WindowsArm64, "win-arm64.exe"),
                (Platform::AndroidArm64, "android-arm64.apk"),
            ] {
                let found = select_update("1.2.0", &candidate.to_string(), platform)
                    .unwrap()
                    .unwrap();
                assert_eq!(found.version, "v1.3");
                assert_eq!(
                    found.download_url,
                    format!("{GITHUB_DOWNLOAD_ROOT}v1.3/DVD-Audio-Maker-v1.3-{suffix}")
                );
            }
        }
    }

    #[test]
    fn compares_numerically_and_selects_only_the_correct_direct_link() {
        assert_eq!(
            RELEASE_API_URL,
            "https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest"
        );
        assert_eq!(
            GITHUB_DOWNLOAD_ROOT,
            "https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/"
        );
        assert_eq!(
            FALLBACK_DOWNLOAD_ROOT,
            "https://dvda.maphymistry.com/releases/download/"
        );
        let latest = release("v1.10").to_string();
        for (platform, suffix) in [
            (Platform::WindowsX64, "win-x64.exe"),
            (Platform::WindowsArm64, "win-arm64.exe"),
            (Platform::AndroidArm64, "android-arm64.apk"),
        ] {
            let found = select_update("1.9.7", &latest, platform).unwrap().unwrap();
            assert_eq!(found.version, "v1.10");
            assert_eq!(
                found.download_url,
                format!("{GITHUB_DOWNLOAD_ROOT}v1.10/DVD-Audio-Maker-v1.10-{suffix}")
            );
        }
        assert!(
            select_update(
                "1.2.0",
                &release("v1.2.1").to_string(),
                Platform::WindowsX64
            )
            .unwrap()
            .is_some()
        );
    }

    #[test]
    fn drafts_previews_and_missing_packages_do_not_produce_notifications() {
        let mut candidate = release("v9.0-rc.1");
        candidate["prerelease"] = json!(true);
        assert_eq!(
            select_update("1.2.0", &candidate.to_string(), Platform::WindowsX64),
            Ok(None)
        );
        candidate = release("v9.0");
        candidate["draft"] = json!(true);
        assert_eq!(
            select_update("1.2.0", &candidate.to_string(), Platform::WindowsX64),
            Ok(None)
        );
        candidate["draft"] = json!(false);
        assert_eq!(
            select_update("1.2.0", &candidate.to_string(), Platform::WindowsX64)
                .unwrap()
                .unwrap()
                .version,
            "v9.0"
        );
        candidate["assets"][2]["state"] = json!("starter");
        assert_eq!(
            select_update("1.2.0", &candidate.to_string(), Platform::WindowsX64),
            Ok(None)
        );
        candidate["assets"] = json!([asset("v9.0", "android-arm64.apk")]);
        assert_eq!(
            select_update("1.2.0", &candidate.to_string(), Platform::WindowsArm64),
            Ok(None)
        );
    }

    #[test]
    fn refuses_malformed_versions_and_untrusted_or_ambiguous_urls() {
        let mut r = release("v1.3");
        assert_eq!(
            select_update("1.2.0", "<html>", Platform::WindowsX64),
            Err(UpdateError::InvalidResponse)
        );
        assert_eq!(
            select_update("not-installed", &r.to_string(), Platform::WindowsX64),
            Err(UpdateError::InvalidCurrentVersion)
        );
        for tag in [
            "v1",
            "v1.3.0-preview",
            "v1.03",
            "v1.3.0/../x",
            "v-1.3",
            "v99999999999.3",
        ] {
            assert_eq!(
                select_update("1.2.0", &release(tag).to_string(), Platform::WindowsX64),
                Err(UpdateError::InvalidReleaseVersion)
            );
        }
        for url in [
            "https://dvda.maphymistry.com.evil.invalid/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://updates.maphymistry.com/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://gh-proxy.com/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://github.com.evil.invalid/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "http://dvda.maphymistry.com/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://dvda.maphymistry.com/Yuzuriha03/DVD-Audio-Maker/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://dvda.maphymistry.com/releases/latest/v1.3/DVD-Audio-Maker-v1.3-win-x64.exe",
            "https://dvda.maphymistry.com/releases/download/v1.3/DVD-Audio-Maker-v1.3-win-arm64.exe",
            "https://dvda.maphymistry.com/releases/download/v1.4/DVD-Audio-Maker-v1.3-win-x64.exe",
        ] {
            r["assets"][2]["browser_download_url"] = json!(url);
            assert_eq!(
                select_update("1.2.0", &r.to_string(), Platform::WindowsX64),
                Err(UpdateError::InvalidAsset)
            );
        }
        r["assets"] = json!([asset("v1.3", "win-x64.exe"), asset("v1.3", "win-x64.exe")]);
        assert_eq!(
            select_update("1.2.0", &r.to_string(), Platform::WindowsX64),
            Err(UpdateError::InvalidAsset)
        );
    }

    #[test]
    fn exposes_asset_digest_and_size_and_normalizes_sha256() {
        let digest = hex_digest(0xab);
        let mut r = release("v1.3");
        r["assets"][2]["size"] = json!(42_123_u64);
        r["assets"][2]["digest"] = json!(format!("SHA256:{}", digest.to_ascii_uppercase()));
        let found = select_update("1.2.0", &r.to_string(), Platform::WindowsX64)
            .unwrap()
            .unwrap();
        assert_eq!(found.size, Some(42_123));
        assert_eq!(found.sha256.as_deref(), Some(digest.as_str()));

        let minimal = select_update("1.2.0", &release("v1.3").to_string(), Platform::WindowsX64)
            .unwrap()
            .unwrap();
        assert_eq!(minimal.size, None);
        assert_eq!(minimal.sha256, None);
    }

    #[test]
    fn falls_back_to_the_release_body_sha256_table() {
        let filename = "DVD-Audio-Maker-v1.3-win-x64.exe";
        let expected = hex_digest(0x5a);
        let mut r = release("v1.3");
        r["body"] = json!(format!(
            "## Changes\n\n- Fixed playback\n\n### SHA-256\n\n| File | SHA-256 |\n| --- | --- |\n| `DVD-Audio-Maker-v1.3-win-arm64.exe` | `{}` |\n| `{filename}` | `{}` |\n\n### Notes\n| `{filename}` | `{}` |",
            hex_digest(0x11),
            expected.to_ascii_uppercase(),
            "not-a-hash"
        ));
        let found = select_update("1.2.0", &r.to_string(), Platform::WindowsX64)
            .unwrap()
            .unwrap();
        assert_eq!(found.sha256.as_deref(), Some(expected.as_str()));

        let mut without_match = release("v1.3");
        without_match["body"] = json!(format!(
            "### SHA-256\n\n| File | SHA-256 |\n| --- | --- |\n| `other.exe` | `{}` |\n",
            hex_digest(0x22)
        ));
        let found = select_update("1.2.0", &without_match.to_string(), Platform::WindowsX64)
            .unwrap()
            .unwrap();
        assert_eq!(found.sha256, None);
    }

    #[test]
    fn rejects_malformed_asset_digests() {
        let valid = hex_digest(0x7c);
        let malformed = [
            String::new(),
            "sha256:".into(),
            "sha256:abc".into(),
            format!("sha512:{valid}"),
            format!("md5:{valid}"),
            format!("sha256:{}g", &valid[..63]),
            format!("sha256:{valid}0"),
            format!(" sha256:{valid}"),
            format!("sha256: {valid}"),
        ];
        for digest in malformed {
            let mut r = release("v1.3");
            r["assets"][2]["digest"] = json!(digest);
            assert_eq!(
                select_update("1.2.0", &r.to_string(), Platform::WindowsX64),
                Err(UpdateError::InvalidAsset)
            );
        }
    }

    #[test]
    fn accepts_matching_sources_and_rejects_conflicts() {
        let filename = "DVD-Audio-Maker-v1.3-win-x64.exe";
        let asset_digest = hex_digest(0x3d);
        let body_digest = hex_digest(0x4e);
        let body = |digest: &str| {
            format!(
                "### SHA-256\n\n| File | SHA-256 |\n| --- | --- |\n| `{filename}` | `{digest}` |\n"
            )
        };

        let mut matching = release("v1.3");
        matching["assets"][2]["digest"] = json!(format!("sha256:{asset_digest}"));
        matching["body"] = json!(body(&asset_digest.to_ascii_uppercase()));
        let found = select_update("1.2.0", &matching.to_string(), Platform::WindowsX64)
            .unwrap()
            .unwrap();
        assert_eq!(found.sha256.as_deref(), Some(asset_digest.as_str()));

        let mut conflicting = release("v1.3");
        conflicting["assets"][2]["digest"] = json!(format!("sha256:{asset_digest}"));
        conflicting["body"] = json!(body(&body_digest));
        assert_eq!(
            select_update("1.2.0", &conflicting.to_string(), Platform::WindowsX64),
            Err(UpdateError::InvalidAsset)
        );

        let mut malformed_body = release("v1.3");
        malformed_body["body"] = json!(body("not-a-sha256-digest"));
        assert_eq!(
            select_update("1.2.0", &malformed_body.to_string(), Platform::WindowsX64),
            Err(UpdateError::InvalidAsset)
        );
    }

    #[test]
    fn streaming_and_one_shot_sha256_helpers_match_the_standard_vector() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_hex(b"abc"), expected);
        let mut hasher = Sha256Hasher::new();
        hasher.update(b"a");
        hasher.update(b"bc");
        assert_eq!(hasher.finalize_hex(), expected);
    }
}
