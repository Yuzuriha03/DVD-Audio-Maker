use dvda_core::{
    app::AppOptions,
    profile::{
        self, CUSTOM_DISC_BYTES_RANGE, GROUP_TRACK_LIMIT_RANGE, MENU_COVER_DIM_RANGE,
        MENU_TRACKS_PER_PAGE_RANGE, NumberRange, parse_integer,
    },
};
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    AppWindow,
    i18n::{Lang, tr},
};

pub(crate) const SAMPLE_RATES: &[i64] = dvda_core::profile::SAMPLE_RATES;
pub(crate) const MENU_NORMS: &[&str] = dvda_core::profile::MENU_NORMS;

pub(crate) fn parse_theme_mode(value: &str) -> i32 {
    match value.trim().to_ascii_lowercase().as_str() {
        "light" => 1,
        "dark" => 2,
        _ => 0,
    }
}

pub(crate) const fn theme_mode_code(mode: i32) -> &'static str {
    match mode {
        1 => "light",
        2 => "dark",
        _ => "system",
    }
}

/// Slint field identifiers map to the same limits as the profile and bridge.
fn field_range(field: i32) -> Option<NumberRange> {
    match field {
        0 => Some(GROUP_TRACK_LIMIT_RANGE),
        1 => Some(MENU_TRACKS_PER_PAGE_RANGE),
        2 => Some(CUSTOM_DISC_BYTES_RANGE),
        _ => None,
    }
}

pub(crate) fn valid_field_number(value: &str, field: i32) -> bool {
    field_range(field).is_some_and(|range| parse_integer(value).is_some_and(|n| range.accepts(n)))
}

pub(crate) fn step_field_number(value: &str, field: i32, delta: i32) -> String {
    let Some(range) = field_range(field) else {
        return value.trim().to_owned();
    };
    let scale = if field == 2 { 100_000_000 } else { 1 };
    let current = profile::integer_or_default(value, range.default);
    current
        .saturating_add(i64::from(delta) * scale)
        .clamp(range.min, range.max)
        .to_string()
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Each switch is an independent, persisted profile option rather than workflow state"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProfileForm {
    pub theme_mode: i32,
    pub source: String,
    pub final_dir: String,
    pub title: String,
    pub capacity_index: i32,
    pub custom_bytes: String,
    pub work_dir: String,
    pub iso_prefix: String,
    pub group_limit: String,
    pub keep_files: bool,
    pub audio_mode: i32,
    pub sample_rate_value: i64,
    pub bits_value: i32,
    pub dither: bool,
    pub import_folder: String,
    pub menu_enabled: bool,
    pub stills: bool,
    pub tracks_per_page: String,
    pub cover_dim: String,
    pub norm_index: i32,
    pub font_sc: String,
    pub font_jp: String,
    pub font_kr: String,
}

impl ProfileForm {
    pub(crate) fn from_options(options: &AppOptions) -> Self {
        let raw = options.profile_values();
        let mode = match options.text("MlpSource").as_str() {
            "lpcm" => 1,
            "external" => 2,
            _ => 0,
        };
        // Keep malformed input editable until shared validation can report it.
        let number = |key: &str, evaluated: &str| {
            let text = raw_or_environment(&raw, key);
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
                options.integer(evaluated).to_string()
            } else {
                trimmed.to_owned()
            }
        };
        let rate = number("DVDA_MLP_SAMPLE_RATE", "MlpSampleRate");
        let bits = number("DVDA_MLP_BITS", "MlpBits");
        let mut custom_bytes = number("DVDA_DISC_BYTES", "DiscBytes");
        if parse_integer(&custom_bytes) == Some(0) {
            custom_bytes = profile::DVD5_BYTES.to_string();
        }
        let capacity = parse_integer(&custom_bytes)
            .filter(|bytes| *bytes > 0)
            .map_or(profile::CAPACITY_CUSTOM, profile::capacity_index);
        Self {
            theme_mode: parse_theme_mode(&raw_or_environment(&raw, "DVDA_UI_THEME")),
            source: options.text("SourceDirectory"),
            final_dir: options.text("FinalDirectory"),
            title: options.text("Title"),
            capacity_index: i32::try_from(capacity).unwrap_or_default(),
            custom_bytes,
            work_dir: options.text("BuildDirectory"),
            iso_prefix: raw_or_environment(&raw, "DVDA_ISO_PREFIX"),
            group_limit: number("DVDA_GROUP_TRACK_LIMIT", "GroupTrackLimit"),
            keep_files: options.keep_task_files(),
            audio_mode: mode,
            sample_rate_value: parse_integer(&rate).unwrap_or_default(),
            bits_value: bits.parse().unwrap_or_default(),
            dither: options.boolean("Dither16"),
            import_folder: raw_or_environment(&raw, "DVDA_MLP_EXTERNAL_DIR"),
            menu_enabled: options.boolean("MenuEnabled"),
            stills: options.boolean("MenuStillPictures"),
            tracks_per_page: number("DVDA_MENU_TRACKS_PER_PAGE", "MenuTracksPerPage"),
            cover_dim: number("DVDA_MENU_COVER_DIM", "MenuCoverDim"),
            norm_index: MENU_NORMS
                .iter()
                .position(|value| *value == options.text("MenuNorm"))
                .map_or(0, |index| i32::try_from(index).unwrap_or(0)),
            font_sc: options.text("MenuFont"),
            font_jp: options.text("MenuFontJapanese"),
            font_kr: options.text("MenuFontKorean"),
        }
    }

    pub(crate) fn from_window(window: &AppWindow) -> Self {
        Self {
            theme_mode: window.get_theme_mode(),
            source: window.get_source().into(),
            final_dir: window.get_final_dir().into(),
            title: window.get_disc_title().into(),
            capacity_index: window.get_capacity_index(),
            custom_bytes: window.get_custom_bytes().into(),
            work_dir: window.get_work_dir().into(),
            iso_prefix: window.get_iso_prefix().into(),
            group_limit: window.get_group_limit().into(),
            keep_files: window.get_keep_files(),
            audio_mode: window.get_audio_mode(),
            sample_rate_value: usize::try_from(window.get_rate_index())
                .ok()
                .and_then(|index| SAMPLE_RATES.get(index).copied())
                .unwrap_or_default(),
            bits_value: window.get_bits_value(),
            dither: window.get_dither(),
            import_folder: window.get_import_folder().into(),
            menu_enabled: window.get_menu_enabled(),
            stills: window.get_stills(),
            tracks_per_page: window.get_tracks_per_page().into(),
            cover_dim: window.get_cover_dim().into(),
            norm_index: window.get_norm_index(),
            font_sc: window.get_font_sc().into(),
            font_jp: window.get_font_jp().into(),
            font_kr: window.get_font_kr().into(),
        }
    }

    pub(crate) fn apply(&self, window: &AppWindow) {
        window.set_theme_mode(self.theme_mode);
        window.set_source(self.source.as_str().into());
        window.set_final_dir(self.final_dir.as_str().into());
        window.set_disc_title(self.title.as_str().into());
        window.set_capacity_index(self.capacity_index);
        window.set_custom_bytes(self.custom_bytes.as_str().into());
        window.set_work_dir(self.work_dir.as_str().into());
        window.set_iso_prefix(self.iso_prefix.as_str().into());
        window.set_group_limit(self.group_limit.as_str().into());
        window.set_keep_files(self.keep_files);
        window.set_audio_mode(self.audio_mode);
        let rate_index = SAMPLE_RATES
            .iter()
            .position(|rate| *rate == self.sample_rate_value)
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1);
        window.set_rate_index(rate_index);
        window.set_bits_value(self.bits_value);
        window.invoke_sync_bit_depth();
        window.set_dither(self.dither);
        window.set_import_folder(self.import_folder.as_str().into());
        window.set_menu_enabled(self.menu_enabled);
        window.set_stills(self.stills);
        window.set_tracks_per_page(self.tracks_per_page.as_str().into());
        let cover_dim_int =
            i32::try_from(MENU_COVER_DIM_RANGE.clamped(parse_integer(&self.cover_dim)))
                .unwrap_or_default();
        window.set_cover_dim_value(cover_dim_int);
        window.set_cover_dim(self.cover_dim.as_str().into());
        window.set_norm_index(self.norm_index);
        window.set_font_sc(self.font_sc.as_str().into());
        window.set_font_jp(self.font_jp.as_str().into());
        window.set_font_kr(self.font_kr.as_str().into());
    }

    pub(crate) fn bits(&self) -> i64 {
        i64::from(self.bits_value)
    }

    pub(crate) fn audio_issue(&self) -> Option<&'static str> {
        dvda_core::profile::validate_audio(
            self.sample_rate_value,
            self.bits(),
            self.audio_mode == 1,
        )
        .map(|issue| issue.code)
    }

    fn validation_values(&self) -> Map<String, Value> {
        let mode = usize::try_from(self.audio_mode)
            .ok()
            .and_then(|index| profile::AUDIO_MODES.get(index));
        let norm = usize::try_from(self.norm_index)
            .ok()
            .and_then(|index| MENU_NORMS.get(index));
        Map::from_iter([
            (
                "DVDA_MLP_SOURCE".into(),
                json!(mode.copied().unwrap_or("invalid")),
            ),
            ("DVDA_MLP_SAMPLE_RATE".into(), json!(self.sample_rate_value)),
            ("DVDA_MLP_BITS".into(), json!(self.bits())),
            (
                "DVDA_GROUP_TRACK_LIMIT".into(),
                json!(self.group_limit.trim()),
            ),
            ("DVDA_MENU".into(), json!(self.menu_enabled)),
            (
                "DVDA_MENU_TRACKS_PER_PAGE".into(),
                json!(self.tracks_per_page.trim()),
            ),
            ("DVDA_MENU_COVER_DIM".into(), json!(self.cover_dim.trim())),
            (
                "DVDA_MENU_NORM".into(),
                json!(norm.copied().unwrap_or("invalid")),
            ),
            (
                profile::CAPACITY_INDEX_KEY.into(),
                json!(self.capacity_index),
            ),
            (
                profile::RAW_CAPACITY_KEY.into(),
                json!(self.custom_bytes.trim()),
            ),
        ])
    }

    pub(crate) fn validate(&self, lang: Lang, for_task: bool) -> Result<(), String> {
        if let Some(issue) = profile::validate_values(&self.validation_values(), for_task).first() {
            return Err(profile::issue_message(lang.code(), issue.code));
        }
        if for_task {
            for (value, key, input) in [
                (&self.source, "source", true),
                (&self.final_dir, "final", false),
                (&self.import_folder, "import_folder", true),
            ] {
                if key == "import_folder" && self.audio_mode != 2 {
                    continue;
                }
                let path = Path::new(value.trim());
                if value.trim().is_empty() || (input && !path.is_dir()) || path.is_file() {
                    return Err(format!("{}: {}", tr(lang, key), tr(lang, "invalid_folder")));
                }
            }
        }
        Ok(())
    }

    // A partly edited number must not prevent saving unrelated preferences.
    // Keep the last valid value in the destination profile, including custom
    // capacity, instead of normalizing an empty editor to DVD5.
    pub(crate) fn autosave_checked(
        &self,
        path: &Path,
        base: Option<&AppOptions>,
        lang: Lang,
    ) -> Result<(), dvda_core::app::ProfileSaveError> {
        let mut values = self.edited_values(base);
        let previous = std::cell::OnceCell::new();
        let mut input = self.validation_values();
        // Inactive menu editors can still contain incomplete input at autosave.
        input.insert("DVDA_MENU".into(), json!(true));
        for issue in profile::validate_values(&input, false) {
            let key = match issue.key {
                profile::RAW_CAPACITY_KEY | profile::CAPACITY_INDEX_KEY => "DVDA_DISC_BYTES",
                other => other,
            };
            let saved = previous.get_or_init(|| AppOptions::load(Some(path)).ok());
            if let Some(old) = saved
                .as_ref()
                .or(base)
                .and_then(|o| o.stored_profile_values.get(key))
            {
                values.insert(key.into(), old.clone());
            } else {
                values.remove(key);
            }
        }
        dvda_core::app::autosave_profile(path, &values, lang.code())
    }

    #[cfg(test)]
    pub(crate) fn autosave(
        &self,
        path: &Path,
        base: Option<&AppOptions>,
        lang: Lang,
    ) -> Result<(), String> {
        self.autosave_checked(path, base, lang)
            .map_err(dvda_core::app::ProfileSaveError::into_message)
    }

    pub(crate) fn edited_values(&self, base: Option<&AppOptions>) -> Map<String, Value> {
        let mut values = base.map_or_else(Map::new, AppOptions::profile_values);
        let mut fields = self.validation_values();
        fields.remove(profile::RAW_CAPACITY_KEY);
        fields.remove(profile::CAPACITY_INDEX_KEY);
        let mut put = |key: &str, value: Value| {
            fields.insert(key.into(), value);
        };
        put("DVDA_UI_THEME", json!(theme_mode_code(self.theme_mode)));
        put("DVDA_SRC", json!(self.source.trim()));
        put("DVDA_FINAL_DIR", json!(self.final_dir.trim()));
        put("DVDA_TITLE", json!(self.title.trim()));
        put(
            "DVDA_DISC_BYTES",
            json!(profile::disc_bytes(
                self.capacity_index.into(),
                parse_integer(&self.custom_bytes)
            )),
        );
        put("DVDA_BUILD_DIR", json!(self.work_dir.trim()));
        put("DVDA_ISO_PREFIX", json!(self.iso_prefix.trim()));
        put("DVDA_MLP_EXTERNAL_DIR", json!(self.import_folder.trim()));
        put("DVDA_DITHER_16", json!(self.dither));
        put("DVDA_MENU_STILLPICS", json!(self.stills));
        put(
            "DVDA_MENU_TRACKS_PER_PAGE",
            json!(MENU_TRACKS_PER_PAGE_RANGE.clamped(parse_integer(&self.tracks_per_page))),
        );
        put(
            "DVDA_MENU_COVER_DIM",
            json!(MENU_COVER_DIM_RANGE.clamped(parse_integer(&self.cover_dim))),
        );
        put("DVDA_MENU_FONT", json!(self.font_sc.trim()));
        put("DVDA_MENU_FONT_JP", json!(self.font_jp.trim()));
        put("DVDA_MENU_FONT_KR", json!(self.font_kr.trim()));
        // Preserve old profiles with just one retention flag until the combined switch changes.
        if base.is_none_or(|options| options.keep_task_files() != self.keep_files) {
            put("DVDA_KEEP_TMP", json!(self.keep_files));
            put("DVDA_KEEP_INTERMEDIATE", json!(self.keep_files));
        }
        for (key, value) in fields {
            values.insert(key, Value::String(value_to_profile_string(value)));
        }
        values
    }

    pub(crate) fn options(
        &self,
        profile_path: &Path,
        default_path: &Path,
        lang: Lang,
    ) -> Result<(AppOptions, AppOptions), String> {
        let base = if profile_path.is_file() {
            AppOptions::load(Some(profile_path))?
        } else {
            AppOptions::load_with_default(None, Some(default_path))?
        };
        let values = self.edited_values(Some(&base));
        let mut options = base.with_profile_values(values)?;
        options.language = lang.code().into();
        Ok((base, options))
    }

    pub(crate) fn save_checked(
        &self,
        path: &Path,
        base: Option<&AppOptions>,
        lang: Lang,
    ) -> Result<(), dvda_core::app::ProfileSaveError> {
        self.validate(lang, false)
            .map_err(dvda_core::app::ProfileSaveError::Other)?;
        dvda_core::app::save_profile_checked(path, &self.edited_values(base), lang.code())
    }

    #[cfg(test)]
    pub(crate) fn save(
        &self,
        path: &Path,
        base: Option<&AppOptions>,
        lang: Lang,
    ) -> Result<(), String> {
        self.save_checked(path, base, lang)
            .map_err(dvda_core::app::ProfileSaveError::into_message)
    }
}

fn raw_or_environment(values: &Map<String, Value>, key: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            values
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into()
        })
}

fn value_to_profile_string(value: Value) -> String {
    match value {
        Value::String(value) => value,
        Value::Bool(value) => {
            if value {
                "on".into()
            } else {
                "off".into()
            }
        }
        Value::Number(value) => value.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn profile_language(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let value: Value = serde_json::from_str(&dvda_core::config_files::decode_text(&bytes)).ok()?;
    value
        .get("Language")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub(crate) fn normalized_profile_path_with_default(value: &str, default: &Path) -> PathBuf {
    let value = value.trim();
    if value.is_empty() {
        return default.to_owned();
    }
    let mut path = PathBuf::from(value);
    if path.extension().is_none() {
        path.set_extension("json");
    }
    path
}

/// The implicit settings destination is chosen once per session. A transient
/// sharing conflict during a later save must neither redirect reads nor move
/// subsequent autosaves to another file.
pub(crate) struct DefaultProfileStore {
    path: PathBuf,
    fallback: Option<PathBuf>,
}

impl DefaultProfileStore {
    pub(crate) fn discover() -> Self {
        Self {
            path: dvda_core::app::default_profile_path(),
            fallback: dvda_core::app::local_profile_path(),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn save(
        &mut self,
        mut save: impl FnMut(&Path) -> Result<(), dvda_core::app::ProfileSaveError>,
    ) -> Result<PathBuf, String> {
        if let Err(first) = save(&self.path) {
            let Some(fallback) = self
                .fallback
                .as_ref()
                .filter(|path| first.is_permission() && **path != self.path)
            else {
                return Err(first.into_message());
            };
            save(fallback)
                .map_err(|second| format!("{}\n{}", first.into_message(), second.into_message()))?;
            self.path.clone_from(fallback);
        }
        Ok(self.path.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_successful_permission_fallback_changes_the_session_path() {
        let portable = PathBuf::from("program/settings.json");
        let local = PathBuf::from("user/settings.json");
        let mut attempts = Vec::new();
        let mut transient = DefaultProfileStore {
            path: portable.clone(),
            fallback: Some(local.clone()),
        };
        let result = transient.save(|path| {
            attempts.push(path.to_owned());
            if path == portable.as_path() {
                Err(dvda_core::app::ProfileSaveError::Other(
                    "sharing violation".into(),
                ))
            } else {
                Ok(())
            }
        });
        assert_eq!(result.unwrap_err(), "sharing violation");
        assert_eq!(transient.path(), portable.as_path());
        assert_eq!(attempts.as_slice(), std::slice::from_ref(&portable));
        transient.save(|_| Ok(())).unwrap();
        assert_eq!(transient.path(), portable.as_path());

        attempts.clear();
        let mut read_only = transient;
        assert!(
            read_only
                .save(|_| Err(dvda_core::app::ProfileSaveError::Permission(
                    "denied".into()
                )))
                .is_err()
        );
        assert_eq!(read_only.path(), portable.as_path());
        read_only
            .save(|path| {
                attempts.push(path.to_owned());
                if path == portable.as_path() {
                    Err(dvda_core::app::ProfileSaveError::Permission(
                        "read-only".into(),
                    ))
                } else {
                    assert_eq!(path, local.as_path());
                    Ok(())
                }
            })
            .unwrap();
        assert_eq!(read_only.path(), local.as_path());
        assert_eq!(attempts, [portable, local.clone()]);
        attempts.clear();
        read_only
            .save(|path| {
                attempts.push(path.to_owned());
                Ok(())
            })
            .unwrap();
        assert_eq!(attempts, [local]);
    }

    #[test]
    fn profile_path_defaults_and_adds_json_extension() {
        let default = Path::new("settings.json");
        assert_eq!(normalized_profile_path_with_default("", default), default);
        assert_eq!(
            normalized_profile_path_with_default("demo", default),
            PathBuf::from("demo.json")
        );
        assert_eq!(
            normalized_profile_path_with_default("demo.json", default),
            PathBuf::from("demo.json")
        );
        assert_eq!(
            normalized_profile_path_with_default("", Path::new("user/settings.json")),
            PathBuf::from("user/settings.json")
        );
    }

    #[test]
    fn numeric_validation_and_stepping_handle_64bit_bounds() {
        assert!(valid_field_number(" 12 ", 1));
        assert!(!valid_field_number("0", 1));
        assert!(!valid_field_number("12.5", 1));
        assert!(!valid_field_number("", 0));

        assert!(valid_field_number("99", 0));
        assert!(!valid_field_number("100", 0));
        assert!(valid_field_number("32", 1));
        assert!(!valid_field_number("33", 1));
        assert!(!valid_field_number("0", 2));
        assert_eq!(step_field_number("1", 2, -1), "1");
        assert!(valid_field_number("8540123136", 2));
        assert!(!valid_field_number("10000000001", 2));

        assert_eq!(step_field_number("99", 0, 1), "99");
        assert_eq!(step_field_number("1", 0, -1), "1");
        assert_eq!(step_field_number("12", 1, 1), "13");
        assert_eq!(step_field_number("bad", 1, 0), "12");
    }

    #[test]
    fn theme_mode_codes_round_trip() {
        assert_eq!(parse_theme_mode(""), 0);
        assert_eq!(parse_theme_mode("system"), 0);
        assert_eq!(parse_theme_mode("Light"), 1);
        assert_eq!(parse_theme_mode("DARK"), 2);
        assert_eq!(theme_mode_code(0), "system");
        assert_eq!(theme_mode_code(1), "light");
        assert_eq!(theme_mode_code(2), "dark");
    }

    #[test]
    fn imported_profile_preserves_invalid_fields_and_independent_retention_flags() {
        let legacy = AppOptions::load(None)
            .unwrap()
            .with_profile_values(Map::from_iter([
                ("DVDA_KEEP_INTERMEDIATE".into(), json!("on")),
                ("DVDA_KEEP_TMP".into(), json!("off")),
                ("DVDA_RESUME".into(), json!("off")),
                ("DVDA_DISC_BYTES".into(), json!("broken")),
                ("DVDA_GROUP_TRACK_LIMIT".into(), json!("101")),
            ]))
            .unwrap();
        let mut imported = ProfileForm::from_options(&legacy);
        assert_eq!(imported.group_limit, "101");
        assert!(imported.keep_files);
        assert!(imported.validate(Lang::En, false).is_err());
        imported.group_limit = "99".into();
        assert_eq!(imported.custom_bytes, "broken");
        assert!(imported.validate(Lang::En, false).is_err());
        imported.custom_bytes = "0".into();
        assert!(imported.validate(Lang::En, false).is_err());
        imported.custom_bytes = "1234".into();
        assert!(imported.validate(Lang::En, false).is_ok());
        let values = imported.edited_values(Some(&legacy));
        assert_eq!(values["DVDA_KEEP_TMP"], "off");
        assert_eq!(values["DVDA_KEEP_INTERMEDIATE"], "on");
        assert_eq!(values["DVDA_RESUME"], "off");
    }

    #[test]
    fn profile_round_trip_preserves_editable_functionality() {
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        let root = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("slint-profile-test-{}", std::process::id()));
        let cleanup = Cleanup(root.clone());
        fs::create_dir_all(&root).unwrap();
        let path = root.join("profile.json");
        fs::write(&path, r#"{"Version":1,"Language":"en","Values":{}}"#).unwrap();
        let base = AppOptions::load(Some(&path)).unwrap();
        let broken = base
            .with_profile_values(Map::from_iter([(
                "DVDA_MLP_SAMPLE_RATE".into(),
                json!("32000"),
            )]))
            .unwrap();
        let unsupported = ProfileForm::from_options(&broken);
        assert_eq!(unsupported.sample_rate_value, 32_000);
        assert_eq!(unsupported.audio_issue(), Some("invalid_sample_rate"));
        assert!(unsupported.save(&path, Some(&broken), Lang::En).is_err());
        let mut form = ProfileForm::from_options(&base);
        assert_eq!(form.theme_mode, 0);
        form.theme_mode = 2;
        form.source = "source".into();
        form.final_dir = "output".into();
        form.title = "Demo".into();
        form.capacity_index = 1;
        form.group_limit = "42".into();
        form.audio_mode = 1;
        form.sample_rate_value = 48_000;
        form.bits_value = 24;
        form.dither = false;
        form.menu_enabled = false;
        form.tracks_per_page = "8".into();
        form.cover_dim = "55".into();
        form.norm_index = 2;
        form.keep_files = true;
        form.save(&path, Some(&base), Lang::En).unwrap();

        let loaded = ProfileForm::from_options(&AppOptions::load(Some(&path)).unwrap());
        assert_eq!(loaded.theme_mode, 2);
        assert_eq!(loaded.source, "source");
        assert_eq!(loaded.final_dir, "output");
        assert_eq!(loaded.title, "Demo");
        assert_eq!(loaded.capacity_index, 1);
        assert_eq!(loaded.group_limit, "42");
        assert_eq!(loaded.audio_mode, 1);
        assert_eq!(loaded.sample_rate_value, 48_000);
        assert_eq!(loaded.bits(), 24);
        assert!(!loaded.dither);
        assert!(!loaded.menu_enabled);
        assert_eq!(loaded.tracks_per_page, "8");
        assert_eq!(loaded.cover_dim, "55");
        assert_eq!(loaded.norm_index, 2);
        assert!(loaded.keep_files);
        for (mode, bits) in [(0, 24), (1, 24), (2, 24), (0, 24), (2, 20), (0, 16)] {
            form.audio_mode = mode;
            form.bits_value = bits;
            form.save(&path, Some(&base), Lang::En).unwrap();
            let next = ProfileForm::from_options(&AppOptions::load(Some(&path)).unwrap());
            assert_eq!(next.bits_value, bits);
        }
        form.audio_mode = 1;
        form.bits_value = 20;
        assert!(form.validate(Lang::En, false).is_err());
        form.bits_value = 24;
        form.cover_dim.clear();
        form.tracks_per_page = "88".into();
        assert!(form.validate(Lang::En, false).is_ok());
        form.menu_enabled = true;
        assert!(form.validate(Lang::En, false).is_err());
        form.group_limit.clear();
        form.theme_mode = 1;
        form.autosave(&path, Some(&base), Lang::Ja).unwrap();
        let saved = ProfileForm::from_options(&AppOptions::load(Some(&path)).unwrap());
        assert_eq!(saved.group_limit, "42");
        assert_eq!(saved.theme_mode, 1);
        assert_eq!(profile_language(&path).as_deref(), Some(Lang::Ja.code()));
        form.menu_enabled = false;
        form.group_limit = "99".into();
        form.source.clear();
        assert!(form.validate(Lang::En, true).is_err());
        drop(cleanup);
    }
}
