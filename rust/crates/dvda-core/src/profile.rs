//! Shared GUI profile contract: editable keys, allowed values and validation.
//!
//! Both GUIs compose the same profile JSON. Capacity bytes, allowed sample
//! rates, bit depths and the LPCM 20-bit rejection live here once; the shells
//! only hold form/widget state and localize the returned issue codes.

use serde::Serialize;
use serde_json::{Map, Value, json};

/// DVD5 capacity in bytes.
pub const DVD5_BYTES: i64 = 4_707_319_808;
/// DVD9 capacity in bytes.
pub const DVD9_BYTES: i64 = 8_540_123_136;
pub const SAMPLE_RATES: &[i64] = &[44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
pub const MLP_BITS: &[i64] = &[16, 20, 24];
pub const LPCM_BITS: &[i64] = &[16, 24];
pub const MENU_NORMS: &[&str] = &["pal", "secam", "ntsc"];
pub const AUDIO_MODES: &[&str] = &["mlp-batch", "lpcm", "external"];
pub const LANGUAGES: &[&str] = &["zh-CN", "zh-TW", "en", "ja", "ko"];

/// Capacity combo indices shared by every GUI.
pub const CAPACITY_DVD5: i64 = 0;
pub const CAPACITY_DVD9: i64 = 1;
pub const CAPACITY_CUSTOM: i64 = 2;

/// Raw custom capacity supplied by a GUI, before fallback to DVD5.
pub const RAW_CAPACITY_KEY: &str = "DVDA_DISC_BYTES_RAW";
/// GUI capacity selector supplied alongside raw custom input during validation.
pub const CAPACITY_INDEX_KEY: &str = "DVDA_CAPACITY_INDEX";

/// Inclusive range and fallback shared by validators, controls and option clamping.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct NumberRange {
    pub min: i64,
    pub max: i64,
    pub default: i64,
}

impl NumberRange {
    pub(crate) const fn integer(default: i64) -> Self {
        Self {
            min: i32::MIN as i64,
            max: i32::MAX as i64,
            default,
        }
    }

    #[must_use]
    pub fn accepts(self, value: i64) -> bool {
        (self.min..=self.max).contains(&value)
    }

    #[must_use]
    pub fn clamped(self, value: Option<i64>) -> i64 {
        value.unwrap_or(self.default).clamp(self.min, self.max)
    }
}

pub const GROUP_TRACK_LIMIT_RANGE: NumberRange = NumberRange {
    min: 1,
    max: 99,
    default: 99,
};
pub const MENU_TRACKS_PER_PAGE_RANGE: NumberRange = NumberRange {
    min: 1,
    max: 32,
    default: 12,
};
pub const MENU_COVER_DIM_RANGE: NumberRange = NumberRange {
    min: 0,
    max: 100,
    default: 35,
};
pub const CUSTOM_DISC_BYTES_RANGE: NumberRange = NumberRange {
    min: 1,
    max: 10_000_000_000,
    default: DVD5_BYTES,
};

/// Parses a trimmed decimal integer without applying GUI-specific fallback rules.
#[must_use]
pub fn parse_integer(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

/// Parses a numeric GUI field, returning the supplied fallback for empty or malformed input.
#[must_use]
pub fn integer_or_default(text: &str, fallback: i64) -> i64 {
    parse_integer(text).unwrap_or(fallback)
}

const TRUE_VALUES: &[&str] = &["on", "1", "true", "yes"];
const FALSE_VALUES: &[&str] = &["off", "0", "false", "no"];

/// Boolean interpretation shared by option evaluation and UI validation.
#[must_use]
pub fn parse_flag_text(text: &str, default_on: bool) -> bool {
    let value = text.trim();
    if default_on {
        !FALSE_VALUES
            .iter()
            .any(|word| value.eq_ignore_ascii_case(word))
    } else {
        TRUE_VALUES
            .iter()
            .any(|word| value.eq_ignore_ascii_case(word))
    }
}

/// Canonical audio mode for option evaluation and GUI validation.
///
/// Empty input keeps the historical default; `batch-mlp` remains a compatible
/// alias for `mlp-batch`.
#[must_use]
pub fn parse_audio_mode(text: &str) -> Option<&'static str> {
    let mode = text.trim();
    if mode.is_empty() || mode.eq_ignore_ascii_case("batch-mlp") {
        return Some("mlp-batch");
    }
    AUDIO_MODES
        .iter()
        .copied()
        .find(|candidate| candidate.eq_ignore_ascii_case(mode))
}

/// Canonical menu video standard for option evaluation and GUI validation.
/// Empty input keeps the historical PAL default.
#[must_use]
pub fn parse_menu_norm(text: &str) -> Option<&'static str> {
    let norm = text.trim();
    if norm.is_empty() {
        return Some("pal");
    }
    MENU_NORMS
        .iter()
        .copied()
        .find(|candidate| candidate.eq_ignore_ascii_case(norm))
}

/// Disk capacity from a combo index and the optional custom byte count.
#[must_use]
pub fn disc_bytes(capacity: i64, custom_bytes: Option<i64>) -> i64 {
    match capacity {
        CAPACITY_DVD9 => DVD9_BYTES,
        CAPACITY_CUSTOM => custom_bytes
            .filter(|value| *value > 0)
            .unwrap_or(DVD5_BYTES),
        _ => DVD5_BYTES,
    }
}

/// Combo index for a stored capacity value.
#[must_use]
pub fn capacity_index(disc_bytes: i64) -> i64 {
    match disc_bytes {
        DVD9_BYTES => CAPACITY_DVD9,
        DVD5_BYTES => CAPACITY_DVD5,
        value if value <= 0 => CAPACITY_DVD5,
        _ => CAPACITY_CUSTOM,
    }
}

/// Defaults for production tasks. The low-level option evaluator also serves
/// callers with their own resume policy.
pub(crate) fn application_defaults(local_app_data: &str) -> Map<String, Value> {
    let mut defaults = crate::options::defaults(local_app_data);
    defaults.insert("DVDA_RESUME".into(), json!("on"));
    defaults
}

/// Editable profile defaults both GUIs start from.
#[must_use]
pub fn gui_defaults() -> Map<String, Value> {
    let mut defaults = application_defaults("");
    // Contract: the evaluator defaults are the source for user data paths (all
    // folders stay empty here so Android can require an explicit SAF grant),
    // while the GUI-controlled option values below are intentionally overridden
    // for the FRB/Android host defaults. Insert (not or_insert) after the
    // documentation above so these values actually take effect.
    for (key, value) in [
        ("DVDA_TITLE_MODE", "album"),
        ("DVDA_ALBUM_LIMIT", "0"),
        ("DVDA_DITHER_16", "on"),
        ("DVDA_KEEP_TMP", "off"),
        ("DVDA_KEEP_INTERMEDIATE", "off"),
    ] {
        defaults.insert(key.to_owned(), Value::String(value.to_owned()));
    }
    defaults
}

/// Localized, user-facing text for a profile validation issue code.
///
/// Uses the one shared localization catalog (Chinese source -> all languages)
/// so a GUI never shows a raw code such as `(invalid_bits)`.
#[must_use]
pub fn issue_message(language: &str, code: &str) -> String {
    let source = match code {
        "invalid_bits" => "MLP 位深必须为 16、20 或 24；LPCM 位深必须为 16 或 24。",
        "invalid_sample_rate" => "MLP 目标采样率无效。",
        "invalid_audio_mode" => {
            return crate::log_view::phrase(
                crate::log_view::Lang::from_code(language),
                "音频编码方式仅支持 MLP 批处理、LPCM 或导入现有 MLP。",
                "音訊編碼方式僅支援 MLP 批次處理、LPCM 或匯入現有 MLP。",
                "Audio mode must be MLP batch, LPCM, or importing existing MLP files.",
                "音声エンコード方式は MLP バッチ、LPCM、または既存 MLP のインポートのみ対応しています。",
                "오디오 인코딩 방식은 MLP 배치, LPCM 또는 기존 MLP 가져오기만 지원합니다.",
            )
            .to_owned();
        }
        "invalid_menu_norm" => {
            return crate::log_view::phrase(
                crate::log_view::Lang::from_code(language),
                "菜单视频制式仅支持 PAL、SECAM 或 NTSC。",
                "選單視訊制式僅支援 PAL、SECAM 或 NTSC。",
                "Menu video standard must be PAL, SECAM, or NTSC.",
                "メニューの映像方式は PAL、SECAM、NTSC のみ対応しています。",
                "메뉴 비디오 표준은 PAL, SECAM, NTSC만 지원합니다.",
            )
            .to_owned();
        }
        "invalid_capacity_index" => {
            return crate::log_view::phrase(
                crate::log_view::Lang::from_code(language),
                "容量选项无效。",
                "容量選項無效。",
                "Capacity selection is invalid.",
                "容量の選択が無効です。",
                "용량 선택이 올바르지 않습니다.",
            )
            .to_owned();
        }
        "invalid_group_track_limit" => {
            return range_message(
                language,
                crate::log_view::phrase(
                    crate::log_view::Lang::from_code(language),
                    "每组最多曲目",
                    "每組最多曲目",
                    "Tracks per group",
                    "グループごとの最大曲数",
                    "그룹당 최대 트랙 수",
                ),
                GROUP_TRACK_LIMIT_RANGE,
            );
        }
        "invalid_tracks_per_page" => {
            return range_message(
                language,
                crate::log_view::phrase(
                    crate::log_view::Lang::from_code(language),
                    "每页曲目数（选曲菜单）",
                    "每頁曲目數（選曲選單）",
                    "Tracks per page",
                    "ページごとの曲数",
                    "페이지당 트랙 수",
                ),
                MENU_TRACKS_PER_PAGE_RANGE,
            );
        }
        "invalid_cover_dim" => {
            return range_message(
                language,
                crate::log_view::phrase(
                    crate::log_view::Lang::from_code(language),
                    "菜单背景封面暗化 (%)",
                    "選單背景封面暗化 (%)",
                    "Menu cover dimming (%)",
                    "メニュー背景の暗さ (%)",
                    "메뉴 배경 어둡기 (%)",
                ),
                MENU_COVER_DIM_RANGE,
            );
        }
        "invalid_custom_bytes" => {
            return range_message(
                language,
                crate::log_view::phrase(
                    crate::log_view::Lang::from_code(language),
                    "自定义容量",
                    "自訂容量",
                    "Custom capacity",
                    "カスタム容量",
                    "사용자 지정 용량",
                ),
                CUSTOM_DISC_BYTES_RANGE,
            );
        }
        _ => return code.to_owned(),
    };
    crate::localization::translate(language, source)
}

fn range_message(language: &str, field: &str, range: NumberRange) -> String {
    let template = crate::log_view::phrase(
        crate::log_view::Lang::from_code(language),
        "{0}：请输入 {1} 至 {2} 的整数。",
        "{0}：請輸入 {1} 至 {2} 的整數。",
        "{0}: Enter a whole number from {1} to {2}.",
        "{0}：{1} から {2} までの整数を入力してください。",
        "{0}: {1}~{2} 사이의 정수를 입력하세요.",
    );
    template
        .replace("{0}", field)
        .replace("{1}", &range.min.to_string())
        .replace("{2}", &range.max.to_string())
}

/// One JSON payload describing schema defaults and allowed values for a GUI.
#[must_use]
pub fn gui_options() -> Value {
    json!({
        "defaults": gui_defaults(),
        "sampleRates": SAMPLE_RATES,
        "mlpBits": MLP_BITS,
        "lpcmBits": LPCM_BITS,
        "menuNorms": MENU_NORMS,
        "audioModes": AUDIO_MODES,
        "trueValues": TRUE_VALUES,
        "falseValues": FALSE_VALUES,
        "languages": LANGUAGES,
        "capacity": {
            "dvd5": DVD5_BYTES,
            "dvd9": DVD9_BYTES,
            "dvd5Index": CAPACITY_DVD5,
            "dvd9Index": CAPACITY_DVD9,
            "customIndex": CAPACITY_CUSTOM,
        },
        "limits": {
            "groupTrackLimit": GROUP_TRACK_LIMIT_RANGE,
            "tracksPerPage": MENU_TRACKS_PER_PAGE_RANGE,
            "coverDim": MENU_COVER_DIM_RANGE,
            "customBytes": CUSTOM_DISC_BYTES_RANGE,
        },
    })
}

/// One profile validation problem; GUIs localize `code` themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileIssue {
    /// Profile key that owns the problem, e.g. `DVDA_MLP_BITS`.
    pub key: &'static str,
    /// Stable code the shells translate, e.g. `invalid_bits`.
    pub code: &'static str,
}

/// Validates the audio rate/bit-depth pair. The LPCM rules match the desktop
/// shell exactly: LPCM accepts 16/24 only, so 20-bit LPCM is an error and is
/// never silently rewritten.
#[must_use]
pub fn validate_audio(rate: i64, bits: i64, lpcm: bool) -> Option<ProfileIssue> {
    if !SAMPLE_RATES.contains(&rate) {
        return Some(ProfileIssue {
            key: "DVDA_MLP_SAMPLE_RATE",
            code: "invalid_sample_rate",
        });
    }
    if !MLP_BITS.contains(&bits) || (lpcm && !LPCM_BITS.contains(&bits)) {
        return Some(ProfileIssue {
            key: "DVDA_MLP_BITS",
            code: "invalid_bits",
        });
    }
    None
}

fn is_auto(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| text.trim().eq_ignore_ascii_case("auto"))
}

fn json_integer(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(parse_integer))
}

fn flag_value(values: &Map<String, Value>, key: &str) -> bool {
    match values.get(key) {
        Some(Value::Bool(value)) => *value,
        Some(Value::String(value)) => parse_flag_text(value, false),
        Some(Value::Number(value)) => value.as_i64().is_some_and(|value| value != 0),
        _ => false,
    }
}

fn optional_integer(
    values: &Map<String, Value>,
    key: &str,
    allow_empty: bool,
) -> Result<Option<i64>, ()> {
    let Some(value) = values.get(key).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        if (allow_empty && trimmed.is_empty()) || trimmed.eq_ignore_ascii_case("auto") {
            return Ok(None);
        }
        return parse_integer(text).map(Some).ok_or(());
    }
    value.as_i64().map(Some).ok_or(())
}

fn push_integer_issue(
    values: &Map<String, Value>,
    issues: &mut Vec<ProfileIssue>,
    key: &'static str,
    range: NumberRange,
    code: &'static str,
    active: bool,
) {
    if !active {
        return;
    }
    match optional_integer(values, key, false) {
        Ok(None) => {}
        Ok(Some(value)) if range.accepts(value) => {}
        _ => issues.push(ProfileIssue { key, code }),
    }
}

fn validate_capacity(values: &Map<String, Value>, issues: &mut Vec<ProfileIssue>) {
    let index = values
        .get(CAPACITY_INDEX_KEY)
        .filter(|value| !value.is_null());
    let custom = if let Some(value) = index {
        let Some(index @ CAPACITY_DVD5..=CAPACITY_CUSTOM) = json_integer(value) else {
            issues.push(ProfileIssue {
                key: CAPACITY_INDEX_KEY,
                code: "invalid_capacity_index",
            });
            return;
        };
        index == CAPACITY_CUSTOM
    } else {
        values
            .get(RAW_CAPACITY_KEY)
            .is_some_and(|value| !value.is_null())
    };
    if custom {
        let valid = values
            .get(RAW_CAPACITY_KEY)
            .and_then(json_integer)
            .is_some_and(|value| CUSTOM_DISC_BYTES_RANGE.accepts(value));
        if !valid {
            issues.push(ProfileIssue {
                key: RAW_CAPACITY_KEY,
                code: "invalid_custom_bytes",
            });
        }
    }
    if custom || index.is_some() {
        return;
    }
    let Some(value) = values
        .get("DVDA_DISC_BYTES")
        .filter(|value| !value.is_null())
    else {
        return;
    };
    if value.as_str().is_some_and(|text| text.trim().is_empty()) || is_auto(value) {
        return;
    }
    let valid = json_integer(value)
        .is_some_and(|value| value == 0 || CUSTOM_DISC_BYTES_RANGE.accepts(value));
    if !valid {
        issues.push(ProfileIssue {
            key: "DVDA_DISC_BYTES",
            code: "invalid_custom_bytes",
        });
    }
}

/// Validates raw or composed GUI profile values using one shared rule set.
///
/// The bool argument remains for the existing bridge interface. The same rules
/// apply when saving profiles and starting tasks, so neither host can accept
/// values that the other rejects.
#[must_use]
pub fn validate_values(values: &Map<String, Value>, _for_task: bool) -> Vec<ProfileIssue> {
    let mut issues = Vec::new();
    let source = match values
        .get("DVDA_MLP_SOURCE")
        .filter(|value| !value.is_null())
    {
        None => Some("mlp-batch"),
        Some(Value::String(text)) => parse_audio_mode(text),
        Some(_) => None,
    };
    if source.is_none() {
        issues.push(ProfileIssue {
            key: "DVDA_MLP_SOURCE",
            code: "invalid_audio_mode",
        });
    }
    let lpcm = source == Some("lpcm");
    match optional_integer(values, "DVDA_MLP_SAMPLE_RATE", true) {
        Ok(None) => {}
        Ok(Some(rate)) if SAMPLE_RATES.contains(&rate) => {}
        _ => issues.push(ProfileIssue {
            key: "DVDA_MLP_SAMPLE_RATE",
            code: "invalid_sample_rate",
        }),
    }
    match optional_integer(values, "DVDA_MLP_BITS", true) {
        Ok(None) => {}
        Ok(Some(bits)) if validate_audio(48_000, bits, lpcm).is_none() => {}
        _ => issues.push(ProfileIssue {
            key: "DVDA_MLP_BITS",
            code: "invalid_bits",
        }),
    }
    push_integer_issue(
        values,
        &mut issues,
        "DVDA_GROUP_TRACK_LIMIT",
        GROUP_TRACK_LIMIT_RANGE,
        "invalid_group_track_limit",
        true,
    );
    let menu = flag_value(values, "DVDA_MENU");
    push_integer_issue(
        values,
        &mut issues,
        "DVDA_MENU_TRACKS_PER_PAGE",
        MENU_TRACKS_PER_PAGE_RANGE,
        "invalid_tracks_per_page",
        menu,
    );
    push_integer_issue(
        values,
        &mut issues,
        "DVDA_MENU_COVER_DIM",
        MENU_COVER_DIM_RANGE,
        "invalid_cover_dim",
        menu,
    );
    if let Some(norm) = values
        .get("DVDA_MENU_NORM")
        .filter(|value| !value.is_null())
    {
        let valid = norm
            .as_str()
            .is_some_and(|text| parse_menu_norm(text).is_some());
        if !valid {
            issues.push(ProfileIssue {
                key: "DVDA_MENU_NORM",
                code: "invalid_menu_norm",
            });
        }
    }
    validate_capacity(values, &mut issues);
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_mapping_round_trips() {
        assert_eq!(disc_bytes(CAPACITY_DVD5, None), DVD5_BYTES);
        assert_eq!(disc_bytes(CAPACITY_DVD9, None), DVD9_BYTES);
        assert_eq!(disc_bytes(CAPACITY_CUSTOM, Some(1_234_567)), 1_234_567);
        assert_eq!(disc_bytes(CAPACITY_CUSTOM, Some(0)), DVD5_BYTES);
        assert_eq!(disc_bytes(CAPACITY_CUSTOM, None), DVD5_BYTES);
        assert_eq!(capacity_index(DVD5_BYTES), CAPACITY_DVD5);
        assert_eq!(capacity_index(DVD9_BYTES), CAPACITY_DVD9);
        assert_eq!(capacity_index(1_234_567), CAPACITY_CUSTOM);
        assert_eq!(capacity_index(0), CAPACITY_DVD5);
    }

    #[test]
    fn audio_validation_matches_the_desktop_rules() {
        assert!(validate_audio(48_000, 24, false).is_none());
        assert!(validate_audio(44_100, 20, false).is_none());
        assert_eq!(
            validate_audio(48_000, 20, true).map(|issue| issue.code),
            Some("invalid_bits")
        );
        assert_eq!(
            validate_audio(32_000, 24, false).map(|issue| issue.code),
            Some("invalid_sample_rate")
        );
        assert_eq!(
            validate_audio(48_000, 32, false).map(|issue| issue.code),
            Some("invalid_bits")
        );
    }

    #[test]
    fn values_validation_uses_the_same_rules_for_saving_and_tasks() {
        let values = json!({
            "DVDA_MLP_SOURCE": "lpcm",
            "DVDA_MLP_SAMPLE_RATE": "48000",
            "DVDA_MLP_BITS": "20",
        });
        let map = values.as_object().unwrap().clone();
        for for_task in [false, true] {
            let issues = validate_values(&map, for_task);
            assert_eq!(issues.len(), 1);
            assert_eq!(issues[0].key, "DVDA_MLP_BITS");
            assert_eq!(issues[0].code, "invalid_bits");
        }
    }

    #[test]
    fn numeric_and_enum_validation_distinguishes_defaults_from_invalid_gui_input() {
        let valid = json!({
            "DVDA_MLP_SOURCE": "mlp-batch",
            "DVDA_MLP_SAMPLE_RATE": "",
            "DVDA_MLP_BITS": "auto",
            "DVDA_GROUP_TRACK_LIMIT": "auto",
            "DVDA_MENU": "on",
            "DVDA_MENU_TRACKS_PER_PAGE": "auto",
            "DVDA_MENU_COVER_DIM": "0",
            "DVDA_MENU_NORM": "",
            "DVDA_CAPACITY_INDEX": 0,
            "DVDA_DISC_BYTES_RAW": "",
        });
        assert_eq!(
            validate_values(valid.as_object().unwrap(), false),
            [] as [ProfileIssue; 0]
        );
        let mut values = valid.as_object().unwrap().clone();
        values.insert("DVDA_MLP_SOURCE".into(), json!("auto"));
        assert_eq!(validate_values(&values, true)[0].code, "invalid_audio_mode");
        values.insert("DVDA_MLP_SOURCE".into(), json!("lpcm"));
        assert_eq!(validate_values(&values, false), [] as [ProfileIssue; 0]);

        let invalid = json!({
            "DVDA_MLP_SOURCE": "unknown",
            "DVDA_MLP_SAMPLE_RATE": "bad",
            "DVDA_MLP_BITS": "bad",
            "DVDA_GROUP_TRACK_LIMIT": "",
            "DVDA_MENU": "off",
            "DVDA_MENU_TRACKS_PER_PAGE": "outside-hidden-menu",
            "DVDA_MENU_COVER_DIM": "101",
            "DVDA_MENU_NORM": "vhs",
            "DVDA_CAPACITY_INDEX": 2,
            "DVDA_DISC_BYTES_RAW": "",
        });
        let issues = validate_values(invalid.as_object().unwrap(), true);
        let codes: Vec<_> = issues.iter().map(|issue| issue.code).collect();
        assert_eq!(
            codes,
            [
                "invalid_audio_mode",
                "invalid_sample_rate",
                "invalid_bits",
                "invalid_group_track_limit",
                "invalid_menu_norm",
                "invalid_custom_bytes",
            ]
        );
    }

    #[test]
    fn capacity_validation_separates_explicit_custom_values_from_legacy_defaults() {
        let with = |values: Value| validate_values(values.as_object().unwrap(), true);
        assert_eq!(
            with(json!({"DVDA_DISC_BYTES": ""})),
            [] as [ProfileIssue; 0]
        );
        assert_eq!(
            with(json!({"DVDA_DISC_BYTES": "0"})),
            [] as [ProfileIssue; 0]
        );
        assert_eq!(
            with(json!({"DVDA_DISC_BYTES": "auto"})),
            [] as [ProfileIssue; 0]
        );
        assert_eq!(
            with(json!({"DVDA_DISC_BYTES": "4707319808"})),
            [] as [ProfileIssue; 0]
        );
        assert_eq!(
            with(json!({"DVDA_DISC_BYTES": "10000000001"}))[0].code,
            "invalid_custom_bytes"
        );
        assert_eq!(
            with(json!({"DVDA_CAPACITY_INDEX": 2, "DVDA_DISC_BYTES_RAW": ""}))[0].code,
            "invalid_custom_bytes"
        );
        assert_eq!(
            with(json!({"DVDA_CAPACITY_INDEX": 2, "DVDA_DISC_BYTES_RAW": "1"})),
            [] as [ProfileIssue; 0]
        );
        assert_eq!(
            with(json!({"DVDA_CAPACITY_INDEX": 1, "DVDA_DISC_BYTES_RAW": ""})),
            [] as [ProfileIssue; 0]
        );
        assert_eq!(
            with(json!({"DVDA_CAPACITY_INDEX": "2", "DVDA_DISC_BYTES_RAW": "10000000000"})),
            [] as [ProfileIssue; 0]
        );
        assert_eq!(
            with(json!({"DVDA_CAPACITY_INDEX": 2, "DVDA_DISC_BYTES_RAW": "auto"}))[0].code,
            "invalid_custom_bytes"
        );
        assert_eq!(
            with(json!({"DVDA_CAPACITY_INDEX": "2", "DVDA_DISC_BYTES_RAW": "10000000001"}))[0].code,
            "invalid_custom_bytes"
        );
        assert_eq!(
            with(json!({"DVDA_CAPACITY_INDEX": 3}))[0].code,
            "invalid_capacity_index"
        );
    }

    #[test]
    fn gui_defaults_override_gui_options_but_keep_folders_empty() {
        let defaults = gui_defaults();
        // Both GUIs must serialize the platform-neutral default; the shared
        // language/font resolver in `app::default_menu_font` picks the real font.
        assert_eq!(defaults["DVDA_MENU_FONT"], "");
        assert_eq!(defaults["DVDA_RESUME"], "on");
        assert_eq!(defaults["DVDA_MENU_FONT_JP"], "");
        assert_eq!(defaults["DVDA_SRC"], "");
        assert_eq!(defaults["DVDA_FINAL_DIR"], "");
        let build_dir = defaults["DVDA_BUILD_DIR"].as_str().unwrap_or_default();
        assert!(build_dir.contains("DVD-Audio-Maker"), "{build_dir}");
        assert!(build_dir.ends_with("build"), "{build_dir}");
    }

    #[test]
    fn issue_messages_are_localized_in_all_five_languages() {
        for language in ["zh-CN", "zh-TW", "en", "ja", "ko"] {
            let bits = issue_message(language, "invalid_bits");
            assert!(bits.contains("16"), "{language}: {bits}");
            assert!(!bits.contains("invalid_bits"), "{language}: {bits}");
            let rate = issue_message(language, "invalid_sample_rate");
            assert!(!rate.contains("invalid_sample_rate"), "{language}: {rate}");
            for code in [
                "invalid_audio_mode",
                "invalid_menu_norm",
                "invalid_capacity_index",
            ] {
                let message = issue_message(language, code);
                assert!(!message.contains(code), "{language}: {message}");
            }
            for (code, min, max) in [
                ("invalid_group_track_limit", "1", "99"),
                ("invalid_tracks_per_page", "1", "32"),
                ("invalid_cover_dim", "0", "100"),
                ("invalid_custom_bytes", "1", "10000000000"),
            ] {
                let message = issue_message(language, code);
                assert!(!message.contains(code), "{language}: {message}");
                assert!(
                    message.contains(min) && message.contains(max),
                    "{language}: {message}"
                );
            }
        }
        assert_eq!(
            issue_message("en", "invalid_bits"),
            "MLP bit depth must be 16, 20, or 24; LPCM bit depth must be 16 or 24."
        );
        assert_eq!(
            issue_message("zh-CN", "invalid_sample_rate"),
            "MLP 目标采样率无效。"
        );
    }

    #[test]
    fn gui_options_expose_defaults_and_allowed_values() {
        let options = gui_options();
        assert_eq!(options["capacity"]["dvd5"], DVD5_BYTES);
        assert_eq!(options["sampleRates"][0], 44_100);
        assert_eq!(options["lpcmBits"][1], 24);
        assert_eq!(options["defaults"]["DVDA_TITLE"], "DVD-Audio");
        assert_eq!(options["defaults"]["DVDA_GROUP_TRACK_LIMIT"], "99");
        assert_eq!(options["limits"]["groupTrackLimit"]["min"], 1);
        assert_eq!(options["limits"]["groupTrackLimit"]["max"], 99);
        assert_eq!(options["limits"]["tracksPerPage"]["min"], 1);
        assert_eq!(options["limits"]["tracksPerPage"]["max"], 32);
        assert_eq!(options["limits"]["coverDim"]["min"], 0);
        assert_eq!(options["limits"]["coverDim"]["max"], 100);
        assert_eq!(options["limits"]["customBytes"]["min"], 1);
        assert_eq!(options["limits"]["customBytes"]["max"], 10_000_000_000_i64);
    }
}
