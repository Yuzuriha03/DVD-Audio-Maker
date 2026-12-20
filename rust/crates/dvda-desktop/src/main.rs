#![deny(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod icon;
mod log_selection;
mod logs;
#[allow(unsafe_code)]
mod native;
mod profile;
mod task;
mod ui_text;
#[allow(unsafe_code)]
mod updates;

use std::{io::Write, path::PathBuf};

use i18n::{Lang, tr};

slint::include_modules!();
include!(concat!(env!("OUT_DIR"), "/runtime.rs"));

fn main() {
    let started = parse_startup_args(
        std::env::args().skip(1),
        std::env::var("DVDA_LANGUAGE").ok().as_deref(),
    )
    .and_then(|args| {
        if updates::finalize_legacy_in_place_rename(
            args.profile.as_deref(),
            args.language.as_deref(),
        ) {
            return Ok(());
        }
        // Extract embedded runtime files asynchronously so the window opens
        // immediately; build workers wait for extraction before resolving paths.
        dvda_core::runtime::start_background_initialize(EMBEDDED_RUNTIME)?;
        app::run(args.profile, args.language.as_deref())
    });
    dvda_core::runtime::shutdown();
    if let Err(error) = started {
        if let Ok((mut file, _)) = logs::open_session_log() {
            let _ = writeln!(file, "[startup] {error}");
        }
        let lang = Lang::from_code("auto");
        let _ = rfd::MessageDialog::new()
            .set_title(tr(lang, "dialog_error_title"))
            .set_description(logs::localized_detail(lang, &error))
            .set_level(rfd::MessageLevel::Error)
            .show();
        std::process::exit(1);
    }
}

#[derive(Debug, PartialEq, Eq)]
struct StartupArgs {
    profile: Option<PathBuf>,
    language: Option<String>,
}

fn parse_startup_args(
    args: impl IntoIterator<Item = String>,
    environment_language: Option<&str>,
) -> Result<StartupArgs, String> {
    let usage = "Usage: DVD-Audio-Maker [--profile profile.json | --config profile.json] [--language auto|en|zh-CN|zh-TW|ja|ko]";
    let mut result = StartupArgs {
        profile: None,
        language: None,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--profile" | "--config" => {
                let value = args
                    .next()
                    .filter(|value| !value.is_empty() && !value.starts_with("--"))
                    .ok_or_else(|| usage.to_owned())?;
                result.profile = Some(PathBuf::from(value));
            }
            "--language" => {
                if result.language.is_some() {
                    return Err(usage.into());
                }
                let value = args
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| usage.to_owned())?;
                result.language = Some(normalize_startup_language(&value)?);
            }
            _ => return Err(format!("Unknown argument: {arg}\n{usage}")),
        }
    }
    if result.language.is_none() {
        result.language = environment_language
            .map(normalize_startup_language)
            .transpose()?;
    }
    Ok(result)
}

fn normalize_startup_language(value: &str) -> Result<String, String> {
    if !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "auto"
            | "zh"
            | "zh-cn"
            | "zh-hans"
            | "zh-tw"
            | "zh-hant"
            | "zh-hk"
            | "zh-mo"
            | "中文"
            | "简体中文"
            | "繁體中文"
            | "繁体中文"
            | "en"
            | "en-us"
            | "en-gb"
            | "english"
            | "ja"
            | "ja-jp"
            | "japanese"
            | "日本語"
            | "ko"
            | "ko-kr"
            | "korean"
            | "한국어"
    ) {
        return Err("Language must be auto, en, zh-CN, zh-TW, ja, or ko.".into());
    }
    Ok(Lang::from_code(value).code().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str], environment: Option<&str>) -> Result<StartupArgs, String> {
        parse_startup_args(args.iter().map(|arg| (*arg).to_owned()), environment)
    }

    #[test]
    fn startup_accepts_profile_and_all_language_aliases() {
        assert_eq!(
            parse(&["--profile", "demo.json", "--language", "zh-Hant"], None).unwrap(),
            StartupArgs {
                profile: Some(PathBuf::from("demo.json")),
                language: Some("zh-TW".into()),
            }
        );
        for alias in ["ko", "ko-KR", "korean", "한국어"] {
            assert_eq!(
                parse(&["--language", alias], None).unwrap().language,
                Some("ko".into())
            );
        }
        assert_eq!(parse(&[], Some("ja")).unwrap().language, Some("ja".into()));
    }

    #[test]
    fn startup_rejects_unknown_or_incomplete_arguments() {
        assert!(parse(&["--profile"], None).is_err());
        assert!(parse(&["--language", "unsupported"], None).is_err());
        assert!(parse(&["--unknown"], None).is_err());
        assert!(parse(&["--language", "en", "--language", "ja"], None).is_err());
    }
}
