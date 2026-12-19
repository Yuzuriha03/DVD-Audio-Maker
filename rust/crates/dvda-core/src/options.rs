//! Configuration evaluation shared by the desktop and development entrypoints.
use crate::config::trim;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// Return the production worker count: one worker per detected logical
/// processor, with a minimum of one and an optional work-item cap.
pub fn worker_count(work_items: usize) -> usize {
    let processors = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    processors.max(1).min(work_items.max(1))
}

const WORK_BUDGET_BYTES: usize = 1024 * 1024 * 1024;

/// Internal scheduler budget for estimable working buffers, not a process RSS
/// limit. Image tasks retain their independent task-level 256 MiB cap; audio
/// workers are charged only for their PCM/decode buffers.
#[derive(Clone, Copy)]
pub(crate) struct WorkBudget {
    total_bytes: usize,
    per_worker_bytes: usize,
}

impl WorkBudget {
    pub(crate) const fn new(total_bytes: usize, per_worker_bytes: usize) -> Self {
        Self {
            total_bytes,
            per_worker_bytes,
        }
    }

    pub(crate) fn audio() -> Self {
        // Encoding and comparison are alternative phases of one work item, so
        // reserve the larger estimate rather than adding both. Six channels is
        // the supported DVD-Audio maximum and keeps scheduling input-agnostic.
        #[cfg(feature = "rust-mlp")]
        let encoding = crate::mlp_stream::pcm_working_bytes(6);
        #[cfg(not(feature = "rust-mlp"))]
        let encoding = 0;
        let comparison = crate::verify_audio_stream::pcm_working_bytes(6).total();
        Self::new(WORK_BUDGET_BYTES, encoding.max(comparison))
    }

    pub(crate) fn workers(self, requested: usize, work_items: usize) -> usize {
        let affordable = (self.total_bytes / self.per_worker_bytes.max(1)).max(1);
        requested.max(1).min(affordable).min(work_items.max(1))
    }
}

#[must_use]
pub fn combine(left: &str, right: &str) -> String {
    if left.is_empty()
        || right.starts_with(['/', '\\'])
        || (right.as_bytes().get(1) == Some(&b':') && right.as_bytes()[0].is_ascii_alphabetic())
    {
        return right.to_owned();
    }
    if right.is_empty() {
        return left.to_owned();
    }
    let separator = if cfg!(windows) { '\\' } else { '/' };
    if left.ends_with(['/', '\\']) {
        format!("{left}{right}")
    } else {
        format!("{left}{separator}{right}")
    }
}

#[must_use]
pub fn defaults(local_app_data: &str) -> Map<String, Value> {
    let mut result = Map::new();
    for (key, value) in [
        ("DVDA_SRC", ""),
        ("DVDA_FINAL_DIR", ""),
        ("DVDA_TITLE", "DVD-Audio"),
        ("DVDA_ISO_PREFIX", ""),
        ("DVDA_DISC_BYTES", ""),
        ("DVDA_MLP_SOURCE", "mlp-batch"),
        ("DVDA_MLP_EXTERNAL_DIR", ""),
        ("DVDA_MLP_METADATA_CONTEXT", ""),
        ("DVDA_MENU", "off"),
        ("DVDA_MENU_STILLPICS", "on"),
        ("DVDA_MENU_NORM", "pal"),
        ("DVDA_MENU_FONT", ""),
        ("DVDA_MENU_FONT_JP", ""),
        ("DVDA_MENU_FONT_KR", ""),
        ("DVDA_AUTHOR_SRC", ""),
        ("DVDA_RESUME", "off"),
        ("DVDA_LOSS_ERROR_S", "0.05"),
        ("DVDA_LOSS_WARN_S", "0.005"),
    ] {
        result.insert(key.into(), json!(value));
    }
    for &(_, key, range) in NUMBER_OPTIONS {
        result.insert(key.into(), json!(range.default.to_string()));
    }
    result.insert(
        "DVDA_BUILD_DIR".into(),
        json!(combine(
            &combine(local_app_data, "DVD-Audio-Maker"),
            "build"
        )),
    );
    result
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Request {
    pub config_path: Option<String>,
    pub file_values: Map<String, Value>,
    pub environment: Map<String, Value>,
    pub defaults: Map<String, Value>,
    pub positive_sign: String,
    pub negative_sign: String,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct OptionValue {
    value: Value,
    error: Option<String>,
}
impl OptionValue {
    fn new(value: impl Serialize) -> Self {
        Self {
            value: json!(value),
            error: None,
        }
    }
    fn failure(message: &str) -> Self {
        Self {
            value: Value::Null,
            error: Some(message.to_owned()),
        }
    }
}

impl Request {
    #[must_use]
    pub fn get(&self, key: &str) -> &str {
        self.get_or(key, "")
    }
    pub fn get_or<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.environment
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
            .or_else(|| {
                self.file_values
                    .get(key)
                    .and_then(Value::as_str)
                    .filter(|v| !v.is_empty())
            })
            .or_else(|| self.defaults.get(key).and_then(Value::as_str))
            .unwrap_or(fallback)
    }
    fn integer(&self, key: &str) -> Option<i64> {
        integer(self.get(key), &self.positive_sign, &self.negative_sign)
    }
    fn int(&self, key: &str, fallback: i32) -> i32 {
        if self.get(key).eq_ignore_ascii_case("auto") {
            return fallback;
        }
        self.integer(key)
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(fallback)
    }
    fn flag(&self, key: &str, default_on: bool) -> bool {
        crate::profile::parse_flag_text(
            self.get_or(key, if default_on { "on" } else { "" }),
            default_on,
        )
    }
    fn source(&self, key: &str) -> &str {
        if self
            .environment
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
        {
            "环境变量"
        } else if self
            .file_values
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
        {
            self.config_path
                .as_deref()
                .unwrap_or("settings.json")
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("")
        } else {
            "默认值"
        }
    }
}

fn integer(text: &str, positive: &str, negative: &str) -> Option<i64> {
    let text = trim(text)
        .trim_end_matches('\0')
        .trim_end_matches(|c: char| c == ' ' || ('\t'..='\r').contains(&c));
    let (negative_value, digits) = if !positive.is_empty() && text.starts_with(positive) {
        (false, &text[positive.len()..])
    } else if !negative.is_empty() && text.starts_with(negative) {
        (true, &text[negative.len()..])
    } else if negative == "−" && text.starts_with('-') {
        (true, &text[1..])
    } else {
        (false, text)
    };
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let magnitude = digits.parse::<u64>().ok()?;
    if negative_value {
        i64::try_from(-i128::from(magnitude)).ok()
    } else {
        i64::try_from(magnitude).ok()
    }
}

fn real(text: &str, fallback: f64) -> f64 {
    let text = trim(text);
    match text.to_ascii_lowercase().as_str() {
        "nan" | "+nan" | "-nan" => f64::from_bits(0xfff8_0000_0000_0000),
        "infinity" | "+infinity" => f64::INFINITY,
        "-infinity" => f64::NEG_INFINITY,
        "inf" | "+inf" | "-inf" => fallback,
        _ => {
            let numeric = text
                .trim_end_matches('\0')
                .trim_end_matches(|c: char| c == ' ' || ('\t'..='\r').contains(&c));
            if numeric
                .bytes()
                .any(|c| !matches!(c, b'0'..=b'9' | b'.' | b'+' | b'-' | b'e' | b'E'))
            {
                fallback
            } else {
                numeric.parse::<f64>().unwrap_or(fallback)
            }
        }
    }
}

/// Shared ISO filename prefix derivation used by every GUI.
#[must_use]
pub fn iso_prefix(title: &str) -> String {
    let mut result = String::new();
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            result.push(ch);
        } else if !result.ends_with('_') {
            result.push('_');
        }
    }
    let result = result.trim_matches('_');
    if result.is_empty() {
        "DVD_Audio".into()
    } else {
        result.into()
    }
}

fn put_paths(r: &Request, properties: &mut Map<String, Value>) {
    let mut put = |name: &str, value: OptionValue| {
        properties.insert(name.into(), json!(value));
    };
    put("ConfigPath", OptionValue::new(&r.config_path));
    for (name, key) in [
        ("SourceDirectory", "DVDA_SRC"),
        ("FinalDirectory", "DVDA_FINAL_DIR"),
        ("FinalDirectoryDisplay", "DVDA_FINAL_DISPLAY_DIR"),
        ("SourceDirectoryDisplay", "DVDA_SRC_DISPLAY_DIR"),
        ("SourceDocuments", "DVDA_SOURCE_DOCUMENTS"),
        ("BuildDirectory", "DVDA_BUILD_DIR"),
        ("AuthorSource", "DVDA_AUTHOR_SRC"),
    ] {
        put(name, OptionValue::new(r.get(key).trim_end_matches('/')));
    }
    let requested_runtime_directory = r.get("DVDA_MENU_NATIVE_DIR");
    let runtime_directory = if requested_runtime_directory.is_empty() {
        crate::runtime::menu_native_dir()
            .map(|path| path.to_string_lossy().into_owned())
            .or_else(|| {
                std::env::var_os("DVDA_MENU_NATIVE_DIR")
                    .map(|value| value.to_string_lossy().into_owned())
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or_default()
    } else {
        requested_runtime_directory.to_owned()
    };
    put("MenuRuntimeDirectory", OptionValue::new(runtime_directory));
    put("Title", OptionValue::new(r.get("DVDA_TITLE")));
    let configured_prefix = r.get("DVDA_ISO_PREFIX");
    put(
        "IsoPrefix",
        OptionValue::new(if configured_prefix.is_empty() {
            iso_prefix(r.get("DVDA_TITLE"))
        } else {
            configured_prefix.into()
        }),
    );
    let build = r.get("DVDA_BUILD_DIR").trim_end_matches('/');
    for (name, file) in [
        ("ManifestPath", "manifest.json"),
        ("ReportPath", "decode_report.txt"),
        ("OutputRoot", "out"),
        ("TemporaryRoot", "tmp"),
        ("IsoDirectory", "iso"),
        ("MlpDirectory", "mlp"),
        ("MlpIndexPath", "mlp_index.json"),
        ("AlacFixDirectory", "alacfix"),
        ("MenuDirectory", "menu"),
        ("BuildLogPath", "build.log"),
        ("PrepareCachePath", "prepare-cache.json"),
        ("PrepareSnapshotPath", "prepare-snapshot.json"),
    ] {
        put(name, OptionValue::new(combine(build, file)));
    }
    let author = r.get("DVDA_AUTHOR_SRC").replace('\\', "/");
    let author = author.trim_end_matches('/');
    let parent = match author.rfind('/') {
        None => ".",
        Some(0) => "/",
        Some(i) => &author[..i],
    };
    put(
        "MenuBinaryDirectory",
        OptionValue::new(if parent.contains('/') {
            format!("{}/menu-bin", parent.trim_end_matches('/'))
        } else {
            combine(parent, "menu-bin")
        }),
    );
}

const NUMBER_OPTIONS: &[(&str, &str, crate::profile::NumberRange)] = &[
    (
        "GroupTrackLimit",
        "DVDA_GROUP_TRACK_LIMIT",
        crate::profile::GROUP_TRACK_LIMIT_RANGE,
    ),
    (
        "MlpSampleRate",
        "DVDA_MLP_SAMPLE_RATE",
        crate::profile::NumberRange::integer(48_000),
    ),
    (
        "MlpBits",
        "DVDA_MLP_BITS",
        crate::profile::NumberRange::integer(24),
    ),
    (
        "MenuTracksPerPage",
        "DVDA_MENU_TRACKS_PER_PAGE",
        crate::profile::MENU_TRACKS_PER_PAGE_RANGE,
    ),
    (
        "MenuIndexMinimumAlbums",
        "DVDA_MENU_INDEX_MIN_ALBUMS",
        crate::profile::NumberRange {
            min: 0,
            ..crate::profile::NumberRange::integer(4)
        },
    ),
    (
        "MenuCoverDim",
        "DVDA_MENU_COVER_DIM",
        crate::profile::MENU_COVER_DIM_RANGE,
    ),
];

fn put_common_options(r: &Request, properties: &mut Map<String, Value>) {
    let mut put = |name: &str, value: OptionValue| {
        properties.insert(name.into(), json!(value));
    };
    for (name, key, default_on) in [
        ("Dither16", "DVDA_DITHER_16", true),
        ("PrepareCacheEnabled", "DVDA_RESUME", false),
        ("ResumeEnabled", "DVDA_RESUME", false),
        ("MenuEnabled", "DVDA_MENU", false),
        ("MenuStillPictures", "DVDA_MENU_STILLPICS", false),
        ("KeepTemporary", "DVDA_KEEP_TMP", false),
        ("KeepIntermediate", "DVDA_KEEP_INTERMEDIATE", false),
    ] {
        put(name, OptionValue::new(r.flag(key, default_on)));
    }
    for &(name, key, range) in NUMBER_OPTIONS {
        let fallback = i32::try_from(range.default).unwrap_or_default();
        let value = range.clamped(Some(i64::from(r.int(key, fallback))));
        put(name, OptionValue::new(value));
    }
    // Menu video standard, passed to the author as --norm; empty means PAL.
    put(
        "MenuNorm",
        match crate::profile::parse_menu_norm(r.get_or("DVDA_MENU_NORM", "pal")) {
            Some(norm) => OptionValue::new(norm),
            None => OptionValue::failure("DVDA_MENU_NORM 仅支持 pal、secam 或 ntsc。"),
        },
    );
}

fn evaluate_properties(r: &Request) -> Map<String, Value> {
    let mut properties = Map::new();
    put_paths(r, &mut properties);
    put_common_options(r, &mut properties);
    let mut put = |name: &str, value: OptionValue| {
        properties.insert(name.into(), json!(value));
    };
    put("PlannedDiscs", OptionValue::new(0));
    put(
        "DiscBytes",
        OptionValue::new(
            r.integer("DVDA_DISC_BYTES")
                .filter(|v| *v != 0)
                .unwrap_or(crate::profile::DVD5_BYTES),
        ),
    );
    put(
        "DiagnosticAlbumLimit",
        OptionValue::new(Some(r.int("DVDA_ALBUM_LIMIT", 0)).filter(|v| *v > 0)),
    );
    let mode = trim(r.get_or("DVDA_TITLE_MODE", "album")).to_ascii_lowercase();
    let mode = if matches!(mode.as_str(), "album" | "one") {
        mode
    } else {
        integer(&mode, &r.positive_sign, &r.negative_sign)
            .filter(|n| *n > 0 && *n <= i64::from(i32::MAX))
            .map_or("album".into(), |n| n.to_string())
    };
    put("DiagnosticTitleMode", OptionValue::new(mode));
    for (name, key, fallback) in [
        ("LossErrorSeconds", "DVDA_LOSS_ERROR_S", 0.05),
        ("LossWarningSeconds", "DVDA_LOSS_WARN_S", 0.005),
    ] {
        put(
            name,
            OptionValue::new(real(r.get(key), fallback).to_bits().cast_signed()),
        );
    }
    for (name, key, slash) in [
        ("MlpBatchTempDirectory", "DVDA_MLP_BATCH_TEMP_DIR", true),
        ("MlpBatchOutputDirectory", "DVDA_MLP_BATCH_OUTPUT_DIR", true),
        ("MlpMetadataContext", "DVDA_MLP_METADATA_CONTEXT", false),
        ("MenuFont", "DVDA_MENU_FONT", false),
        ("MenuFontJapanese", "DVDA_MENU_FONT_JP", false),
        ("MenuFontKorean", "DVDA_MENU_FONT_KR", false),
    ] {
        let value = trim(r.get(key));
        put(
            name,
            OptionValue::new(if slash {
                value.trim_end_matches('/')
            } else {
                value
            }),
        );
    }
    let raw_source = trim(r.get("DVDA_MLP_SOURCE"));
    let source = match crate::profile::parse_audio_mode(raw_source) {
        Some(mode) => Ok(mode),
        None if raw_source.eq_ignore_ascii_case("ffmpeg") => Err(
            "FFmpeg MLP 编码分支已移除，请将 DVDA_MLP_SOURCE 改为 mlp-batch、lpcm 或 external。",
        ),
        None => Err("DVDA_MLP_SOURCE 仅支持 mlp-batch、lpcm 或 external（外部文件）。"),
    };
    put(
        "MlpSource",
        match source {
            Ok(v) => OptionValue::new(v),
            Err(e) => OptionValue::failure(e),
        },
    );
    let build = r.get("DVDA_BUILD_DIR").trim_end_matches('/');
    let external = trim(r.get("DVDA_MLP_EXTERNAL_DIR")).trim_end_matches('/');
    put(
        "MlpExternalDirectory",
        if external.is_empty() {
            match source {
                Ok("mlp-batch") => OptionValue::new(combine(build, "mlp")),
                Ok(_) => OptionValue::new(""),
                Err(e) => OptionValue::failure(e),
            }
        } else {
            OptionValue::new(external)
        },
    );
    properties
}

#[must_use]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public option evaluation retains its owned Request API"
)]
pub fn evaluate(request: Request) -> Value {
    let r = &request;
    let properties = evaluate_properties(r);
    let keys: BTreeSet<_> = r
        .defaults
        .keys()
        .chain(r.file_values.keys())
        .cloned()
        .collect();
    let mut keys: Vec<_> = keys.into_iter().collect();
    keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let all_keys: BTreeSet<_> = keys.iter().chain(r.environment.keys()).collect();
    let raw: Map<String, Value> = all_keys
        .iter()
        .map(|k| ((*k).clone(), json!(r.get(k))))
        .collect();
    let sources: Map<String, Value> = all_keys
        .iter()
        .map(|k| ((*k).clone(), json!(r.source(k))))
        .collect();
    let mut overrides: Vec<_> = r
        .environment
        .iter()
        .filter(|(_, v)| v.as_str().is_some_and(|v| !v.is_empty()))
        .map(|(k, _)| k)
        .collect();
    overrides.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let missing: Vec<_> = ["DVDA_SRC", "DVDA_FINAL_DIR"]
        .into_iter()
        .filter(|k| r.get(k).is_empty())
        .collect();
    json!({"Properties": properties, "Raw": raw, "Sources": sources, "EffectiveKeys": keys, "Overrides": overrides, "MissingRequired": missing})
}

/// # Errors
/// Returns an error for an unknown operation, a non-string defaults path, an
/// evaluation request that cannot be deserialized, or missing/non-string shell
/// assignment keys and values.
pub fn dispatch(operation: &str, request: Value) -> Result<Value, String> {
    match operation {
        "options.defaults" => Ok(json!(defaults(
            request
                .as_str()
                .ok_or("Expected local application data path")?
        ))),
        "options.evaluate" => Ok(evaluate(
            serde_json::from_value(request).map_err(|e| e.to_string())?,
        )),
        "shell.assignment" => {
            let key = request["Key"].as_str().ok_or("Missing shell key")?;
            let value = request["Value"].as_str().ok_or("Missing shell value")?;
            Ok(json!(format!(
                "{key}='{}'",
                value.replace(char::from(39), "'\\''")
            )))
        }
        _ => Err(format!("Unsupported options operation: {operation}")),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_budget_caps_workers_and_degrades_to_one() {
        assert_eq!(WorkBudget::new(100, 30).workers(8, 8), 3);
        assert_eq!(WorkBudget::new(100, 30).workers(2, 8), 2);
        assert_eq!(WorkBudget::new(100, 30).workers(8, 2), 2);
        assert_eq!(WorkBudget::new(29, 30).workers(8, 8), 1);
        assert_eq!(WorkBudget::new(0, 30).workers(0, 0), 1);

        let audio = WorkBudget::audio();
        assert_eq!(audio.workers(2, 99), 2);
        assert_eq!(audio.workers(1024, 99), 99);
    }

    #[test]
    fn floating_option_bits_round_trip_through_signed_json_integers() {
        for (text, expected) in [
            ("-0", (-0.0_f64).to_bits()),
            ("-0.05", (-0.05_f64).to_bits()),
            ("-infinity", f64::NEG_INFINITY.to_bits()),
            ("nan", 0xfff8_0000_0000_0000),
        ] {
            let mut environment = Map::new();
            environment.insert("DVDA_LOSS_ERROR_S".into(), json!(text));
            let evaluated = evaluate(Request {
                config_path: None,
                file_values: Map::new(),
                environment,
                defaults: defaults("."),
                positive_sign: "+".into(),
                negative_sign: "-".into(),
            });
            let encoded = evaluated["Properties"]["LossErrorSeconds"]["Value"]
                .as_i64()
                .unwrap();
            assert_eq!(encoded.cast_unsigned(), expected);
        }
    }
}
