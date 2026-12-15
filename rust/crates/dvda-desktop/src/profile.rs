use dvda_core::app::AppOptions;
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

/// Live 64-bit validation for Slint `NumberBox` fields:
/// `0` = group track limit (`1..=99`), `1` = menu tracks per page (`1..=32`),
/// `2` = custom disc capacity in bytes (`1..=10_000_000_000`).
pub(crate) fn valid_field_number(value: &str, field: i32) -> bool {
    match field {
        0 => valid_integer(value, 1, 99),
        1 => valid_integer(value, 1, 32),
        2 => valid_integer(value, 1, 10_000_000_000),
        _ => false,
    }
}

pub(crate) fn step_field_number(value: &str, field: i32, delta: i32) -> String {
    let (fallback, min, max, scale) = match field {
        0 => (99_i64, 1_i64, 99_i64, 1_i64),
        1 => (12, 1, 32, 1),
        2 => (
            dvda_core::profile::DVD5_BYTES,
            1,
            10_000_000_000,
            100_000_000,
        ),
        _ => return value.trim().to_owned(),
    };
    let current = value.trim().parse::<i64>().unwrap_or(fallback);
    current
        .saturating_add(i64::from(delta).saturating_mul(scale))
        .clamp(min, max)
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
        // The evaluator defaults malformed integers to 48 kHz. Preserve invalid
        // input until the desktop has had a chance to report the problem.
        let rate = raw_or_environment(&raw, "DVDA_MLP_SAMPLE_RATE");
        let rate = match rate.trim() {
            "" => options.integer("MlpSampleRate"),
            value if value.eq_ignore_ascii_case("auto") => options.integer("MlpSampleRate"),
            value => value.parse().unwrap_or_default(),
        };
        let bits = options.integer("MlpBits");
        Self {
            theme_mode: parse_theme_mode(&raw_or_environment(&raw, "DVDA_UI_THEME")),
            source: options.text("SourceDirectory"),
            final_dir: options.text("FinalDirectory"),
            title: options.text("Title"),
            capacity_index: i32::try_from(dvda_core::profile::capacity_index(
                options.integer("DiscBytes"),
            ))
            .unwrap_or(2),
            custom_bytes: options.integer("DiscBytes").to_string(),
            work_dir: options.text("BuildDirectory"),
            iso_prefix: raw_or_environment(&raw, "DVDA_ISO_PREFIX"),
            group_limit: options.integer("GroupTrackLimit").to_string(),
            keep_files: options.boolean("KeepTemporary") || options.boolean("KeepIntermediate"),
            audio_mode: mode,
            sample_rate_value: rate,
            bits_value: i32::try_from(bits).unwrap_or_default(),
            dither: options.boolean("Dither16"),
            import_folder: raw_or_environment(&raw, "DVDA_MLP_EXTERNAL_DIR"),
            menu_enabled: options.boolean("MenuEnabled"),
            stills: options.boolean("MenuStillPictures"),
            tracks_per_page: options.integer("MenuTracksPerPage").to_string(),
            cover_dim: options.integer("MenuCoverDim").to_string(),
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
        window.set_dither(self.dither);
        window.set_import_folder(self.import_folder.as_str().into());
        window.set_menu_enabled(self.menu_enabled);
        window.set_stills(self.stills);
        window.set_tracks_per_page(self.tracks_per_page.as_str().into());
        let cover_dim_int =
            i32::try_from(parse_i64(&self.cover_dim, 35).clamp(0, 100)).unwrap_or(35);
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

    pub(crate) fn validate(&self, lang: Lang, for_task: bool) -> Result<(), String> {
        if let Some(issue) = self.audio_issue() {
            return Err(tr(lang, issue).into());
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
        for (value, key, min, max, active) in [
            (&self.group_limit, "group_limit", 1, 99, true),
            (&self.tracks_per_page, "tracks", 1, 32, self.menu_enabled),
            (&self.cover_dim, "cover", 0, 100, self.menu_enabled),
            (
                &self.custom_bytes,
                "custom_bytes",
                1,
                10_000_000_000,
                self.capacity_index == 2,
            ),
        ] {
            if active && !valid_integer(value, min, max) {
                return Err(format!(
                    "{}: {}",
                    tr(lang, key),
                    tr(lang, "invalid_integer")
                        .replace("{0}", &min.to_string())
                        .replace("{1}", &max.to_string())
                ));
            }
        }
        Ok(())
    }

    // A partly edited number must not prevent saving unrelated preferences.
    // Keep the last valid value in the destination profile, including custom
    // capacity, instead of normalizing an empty editor to DVD5.
    pub(crate) fn autosave(
        &self,
        path: &Path,
        base: Option<&AppOptions>,
        lang: Lang,
    ) -> Result<(), String> {
        let mut values = self.edited_values(base);
        let previous = std::cell::OnceCell::new();
        for (key, valid) in [
            (
                "DVDA_GROUP_TRACK_LIMIT",
                valid_field_number(&self.group_limit, 0),
            ),
            (
                "DVDA_MENU_TRACKS_PER_PAGE",
                valid_field_number(&self.tracks_per_page, 1),
            ),
            (
                "DVDA_MENU_COVER_DIM",
                valid_integer(&self.cover_dim, 0, 100),
            ),
            (
                "DVDA_DISC_BYTES",
                self.capacity_index != 2 || valid_field_number(&self.custom_bytes, 2),
            ),
        ] {
            if !valid {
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
        }
        dvda_core::app::autosave_profile(path, &values, lang.code())
    }

    pub(crate) fn edited_values(&self, base: Option<&AppOptions>) -> Map<String, Value> {
        let mut values = base.map_or_else(Map::new, AppOptions::profile_values);
        let normalized = self.normalized_values();
        for (key, value) in normalized {
            let raw = match key.as_str() {
                "UiTheme" => "DVDA_UI_THEME",
                "SourceDirectory" => "DVDA_SRC",
                "FinalDirectory" => "DVDA_FINAL_DIR",
                "Title" => "DVDA_TITLE",
                "DiscBytes" => "DVDA_DISC_BYTES",
                "BuildDirectory" => "DVDA_BUILD_DIR",
                "IsoPrefix" => "DVDA_ISO_PREFIX",
                "GroupTrackLimit" => "DVDA_GROUP_TRACK_LIMIT",
                "MlpSource" => "DVDA_MLP_SOURCE",
                "MlpExternalDirectory" => "DVDA_MLP_EXTERNAL_DIR",
                "MlpSampleRate" => "DVDA_MLP_SAMPLE_RATE",
                "MlpBits" => "DVDA_MLP_BITS",
                "Dither16" => "DVDA_DITHER_16",
                "MenuEnabled" => "DVDA_MENU",
                "MenuStillPictures" => "DVDA_MENU_STILLPICS",
                "MenuTracksPerPage" => "DVDA_MENU_TRACKS_PER_PAGE",
                "MenuCoverDim" => "DVDA_MENU_COVER_DIM",
                "MenuNorm" => "DVDA_MENU_NORM",
                "MenuFont" => "DVDA_MENU_FONT",
                "MenuFontJapanese" => "DVDA_MENU_FONT_JP",
                "MenuFontKorean" => "DVDA_MENU_FONT_KR",
                "KeepTemporary" => "DVDA_KEEP_TMP",
                "KeepIntermediate" => "DVDA_KEEP_INTERMEDIATE",
                "ResumeEnabled" => "DVDA_RESUME",
                _ => continue,
            };
            values.insert(raw.into(), Value::String(value_to_profile_string(value)));
        }
        values.insert(
            "DVDA_MENU_INDEX_MIN_ALBUMS".into(),
            Value::String("4".into()),
        );
        values
    }

    fn normalized_values(&self) -> Map<String, Value> {
        let mut values = Map::new();
        let mut put = |key: &str, value: Value| {
            values.insert(key.into(), value);
        };
        put("UiTheme", json!(theme_mode_code(self.theme_mode)));
        put("SourceDirectory", json!(self.source.trim()));
        put("FinalDirectory", json!(self.final_dir.trim()));
        put("Title", json!(self.title.trim()));
        put(
            "DiscBytes",
            json!(dvda_core::profile::disc_bytes(
                self.capacity_index.into(),
                Some(parse_i64(
                    &self.custom_bytes,
                    dvda_core::profile::DVD5_BYTES
                ))
            )),
        );
        put("BuildDirectory", json!(self.work_dir.trim()));
        put("IsoPrefix", json!(self.iso_prefix.trim()));
        put("GroupTrackLimit", json!(parse_i64(&self.group_limit, 99)));
        put("PrepareCacheEnabled", json!(true));
        put("ResumeEnabled", json!(true));
        put(
            "MlpSource",
            json!(match self.audio_mode {
                1 => "lpcm",
                2 => "external",
                _ => "mlp-batch",
            }),
        );
        put("MlpExternalDirectory", json!(self.import_folder.trim()));
        put("MlpSampleRate", json!(self.sample_rate_value));
        put("MlpBits", json!(self.bits()));
        put("Dither16", json!(self.dither));
        put("MenuEnabled", json!(self.menu_enabled));
        put("MenuStillPictures", json!(self.stills));
        put(
            "MenuTracksPerPage",
            json!(parse_i64(&self.tracks_per_page, 12).clamp(1, 32)),
        );
        put(
            "MenuCoverDim",
            json!(parse_i64(&self.cover_dim, 35).clamp(0, 100)),
        );
        put(
            "MenuNorm",
            json!(
                MENU_NORMS
                    .get(usize::try_from(self.norm_index.max(0)).unwrap_or(0))
                    .copied()
                    .unwrap_or("pal")
            ),
        );
        put("MenuFont", json!(self.font_sc.trim()));
        put("MenuFontJapanese", json!(self.font_jp.trim()));
        put("MenuFontKorean", json!(self.font_kr.trim()));
        put("KeepTemporary", json!(self.keep_files));
        put("KeepIntermediate", json!(self.keep_files));
        values
    }

    pub(crate) fn options(
        &self,
        profile_path: &Path,
        lang: Lang,
    ) -> Result<(AppOptions, AppOptions), String> {
        let base = if profile_path.is_file() {
            AppOptions::load(Some(profile_path))?
        } else {
            AppOptions::load(None)?
        };
        let values = self.edited_values(Some(&base));
        let mut options = base.with_profile_values(values)?;
        options.language = lang.code().into();
        Ok((base, options))
    }

    pub(crate) fn save(
        &self,
        path: &Path,
        base: Option<&AppOptions>,
        lang: Lang,
    ) -> Result<(), String> {
        self.validate(lang, false)?;
        dvda_core::app::save_profile(path, &self.edited_values(base), lang.code())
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

fn parse_i64(value: &str, fallback: i64) -> i64 {
    value.trim().parse().unwrap_or(fallback)
}

fn valid_integer(value: &str, min: i64, max: i64) -> bool {
    value
        .trim()
        .parse::<i64>()
        .is_ok_and(|number| (min..=max).contains(&number))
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

pub(crate) fn normalized_profile_path(value: &str) -> PathBuf {
    let mut path = PathBuf::from(value.trim());
    if path.as_os_str().is_empty() {
        path = dvda_core::app::default_profile_path();
    }
    if path.extension().is_none() {
        path.set_extension("json");
    }
    path
}

/// Retry only writes to the implicit settings file. A user-selected path must
/// either receive the requested file or report the original error.
pub(crate) fn save_default_profile(
    save: impl Fn(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let primary = dvda_core::app::default_profile_path();
    save_with_fallback(primary, dvda_core::app::local_profile_path(), save)
}

fn save_with_fallback(
    primary: PathBuf,
    local: Option<PathBuf>,
    save: impl Fn(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let Err(first) = save(&primary) else {
        return Ok(primary);
    };
    let Some(fallback) = local.filter(|path| *path != primary) else {
        return Err(first);
    };
    save(&fallback).map_err(|second| format!("{first}\n{second}"))?;
    Ok(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_retries_the_user_path_only_on_failure() {
        let adjacent = PathBuf::from("program/settings.json");
        let local = PathBuf::from("user/settings.json");
        let saved = save_with_fallback(adjacent.clone(), Some(local.clone()), |path| {
            if path == adjacent {
                Err("read-only".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(saved.unwrap(), local);
        assert_eq!(
            save_with_fallback(adjacent.clone(), Some(local), |_| Ok(())).unwrap(),
            adjacent
        );
    }

    #[test]
    fn profile_path_defaults_and_adds_json_extension() {
        assert!(normalized_profile_path("").ends_with("settings.json"));
        assert_eq!(normalized_profile_path("demo"), PathBuf::from("demo.json"));
        assert_eq!(
            normalized_profile_path("demo.json"),
            PathBuf::from("demo.json")
        );
    }

    #[test]
    fn numeric_validation_and_stepping_handle_64bit_bounds() {
        assert!(valid_integer(" 12 ", 1, 32));
        assert!(!valid_integer("0", 1, 32));
        assert!(!valid_integer("12.5", 1, 32));
        assert!(!valid_integer("", 0, 100));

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
