//! Shared log-line classification, hiding rules and rendering for every GUI.
//!
//! The Windows desktop shell and the Flutter/FRB Android host both call this
//! module, so one task produces the same log semantics on every platform.
//! Rendering is pure text; widgets, panels and colours stay in the shells.

use serde_json::Value;

use crate::localization;
use crate::task_log;

/// GUI languages. Codes match the profile `Language` values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Zh,
    ZhHant,
    En,
    Ja,
    Ko,
}

impl Lang {
    /// Maps a profile/UI language code onto the supported enum.
    #[must_use]
    pub fn from_code(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "zh-hans" => Self::Zh,
            "zh-tw" | "zh-hant" | "zh-hk" | "zh-mo" => Self::ZhHant,
            "ja" | "ja-jp" => Self::Ja,
            "ko" | "ko-kr" => Self::Ko,
            _ => Self::En,
        }
    }

    /// Canonical profile language code for localization lookups.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Zh => "zh-CN",
            Self::ZhHant => "zh-TW",
            Self::En => "en",
            Self::Ja => "ja",
            Self::Ko => "ko",
        }
    }
}

/// Picks the localized variant of one fixed message.
#[must_use]
pub fn phrase(
    lang: Lang,
    zh: &'static str,
    hant: &'static str,
    en: &'static str,
    ja: &'static str,
    ko: &'static str,
) -> &'static str {
    match lang {
        Lang::Zh => zh,
        Lang::ZhHant => hant,
        Lang::En => en,
        Lang::Ja => ja,
        Lang::Ko => ko,
    }
}

/// One `[space]` capacity warning rendered for every GUI.
///
/// The pipeline emits this fixed English wire format; the shared renderer
/// localizes the purpose, volume and both byte counts. Windows and Android
/// therefore show exactly the same sentence.
#[must_use]
pub fn space_message(lang: Lang, text: &str) -> Option<String> {
    let value = text.strip_prefix("[space] ")?;
    let (head, available) = value.rsplit_once(", available ")?;
    let (head, required) = head.rsplit_once(", required ")?;
    let required = required.strip_suffix(" B")?.parse::<u64>().ok()?;
    #[allow(
        clippy::cast_precision_loss,
        reason = "Human-readable GiB retains the existing f64 rounding to two decimals, not exact byte arithmetic"
    )]
    let gib = |bytes: u64| format!("{:.2} GiB", bytes as f64 / 1_073_741_824.0);
    let available = if available == "unknown" {
        phrase(lang, "未知", "未知", "unknown", "不明", "알 수 없음").to_owned()
    } else {
        let bytes = available.strip_suffix(" B")?.parse::<u64>().ok()?;
        gib(bytes)
    };
    let (volume, purpose) = head.split_once(": ")?;
    let purpose = if purpose == "MLP 编码输出" {
        phrase(
            lang,
            "MLP 编码输出",
            "MLP 編碼輸出",
            "MLP encoding output",
            "MLP エンコード出力",
            "MLP 인코딩 출력",
        )
        .into()
    } else if purpose == "author 中间产物与暂存 ISO + 成品 ISO 集合" {
        phrase(
            lang,
            "制盘临时文件与成品 ISO",
            "光碟製作暫存檔案與成品 ISO",
            "Authoring temporary files and finished ISOs",
            "作成用一時ファイルと完成 ISO",
            "제작 임시 파일 및 완성된 ISO",
        )
        .into()
    } else {
        localization::translate(lang.code(), purpose)
    };
    Some(match lang {
        Lang::Zh => format!(
            "空间检查 · {volume} · {purpose}：预计需要 {}，可用 {available}。",
            gib(required)
        ),
        Lang::ZhHant => format!(
            "空間檢查 · {volume} · {purpose}：預計需要 {}，可用 {available}。",
            gib(required)
        ),
        Lang::En => format!(
            "Space check · {volume} · {purpose}: estimated {}, available {available}.",
            gib(required)
        ),
        Lang::Ja => format!(
            "空き容量確認 · {volume} · {purpose}：必要量の目安 {}、使用可能 {available}。",
            gib(required)
        ),
        Lang::Ko => format!(
            "공간 확인 · {volume} · {purpose}: 예상 필요 {}, 사용 가능 {available}.",
            gib(required)
        ),
    })
}

/// Prefixes that only carry decoder/author chatter and are never shown.
const HIDDEN_NOISE_PREFIXES: &[&str] = &[
    "out_time_us=",
    "Number of samples:",
    "[menu-cover] oversized ",
    "WARN: Button y coordinates are odd for button ",
];

/// Prefixes excluded from the desktop summary pane but kept in the archive.
const HIDDEN_SUMMARY_DETAIL_PREFIXES: &[&str] =
    &["[debug]", "[MLP] 临时目录:", "[MLP] MLP 输出目录:"];

/// Activity-line prefixes that may replace the current task status.
const ACTIVITY_PREFIXES: &[&str] = &[
    "[MLP-CHECK]",
    "[MLP-PROGRESS]",
    "[MLP-FINALIZE]",
    "[menu-cover]",
    "[menu]",
    "[author]",
    "[verify]",
    "[LPCM]",
    "[续跑]",
    "[恢复]",
    "[TASK]",
];

/// Summary prefixes that are meaningful task state, not chatter.
const SUMMARY_PREFIXES: &[&str] = &[
    "发现 ",
    "共需重采样 ",
    "[缓存]",
    "[MLP]",
    "[MLP-PROGRESS] ",
    "[MLP-CHECK] ",
    "[MLP DLL]",
    "[menu-cover]",
    "[LPCM]",
    "[prepare]",
    "[build]",
    "[verify]",
    "[author] disc ",
    "[resume]",
    "[menu]",
    "[续跑]",
    "[恢复]",
    "总计 ",
    "总曲目 ",
    "第 ",
    "容量检查：",
    "=== 分盘结果",
    "成品：",
    "报告已写入:",
    "manifest.json 已生成",
    "[信息]",
    "[資訊]",
    "[bridge]",
];

/// Severity bucket parsed from a bracketed diagnostic prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Error,
    Warning,
    Info,
}

fn split_diagnostic_code(text: &str) -> (&str, Option<&str>) {
    let trimmed = text.trim_end();
    if let Some((message, code)) = trimmed.rsplit_once(" [")
        && let Some(code) = code.strip_suffix(']')
        && !code.is_empty()
        && !code.contains(['[', ']', ' ', '\t', '\r', '\n'])
    {
        return (message.trim_end(), Some(code));
    }
    (trimmed, None)
}

const ERROR_PREFIXES: &[&str] = &["[error]", "[err]", "[fail]", "[fatal]", "[错误]", "[錯誤]"];
const WARNING_PREFIXES: &[&str] = &["[warn]", "[warning]", "[war]", "[警告]"];
const INFO_PREFIXES: &[&str] = &["[info]", "[information]", "[信息]", "[資訊]"];
const TRANSLATED_PREFIXES: &[&str] = &[
    "[error]",
    "[err]",
    "[fail]",
    "[fatal]",
    "[错误]",
    "[錯誤]",
    "[エラー]",
    "[오류]",
    "[실패]",
    "[warn]",
    "[warning]",
    "[war]",
    "[警告]",
    "[경고]",
    "[info]",
    "[information]",
    "[信息]",
    "[資訊]",
    "[情報]",
    "[정보]",
];

fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let (head, tail) = text.split_at_checked(prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then_some(tail)
}

fn diagnostic_prefix(text: &str) -> Option<(DiagnosticLevel, &str)> {
    for (level, prefixes) in [
        (DiagnosticLevel::Error, ERROR_PREFIXES),
        (DiagnosticLevel::Warning, WARNING_PREFIXES),
        (DiagnosticLevel::Info, INFO_PREFIXES),
    ] {
        for prefix in prefixes {
            if let Some(rest) = strip_prefix_ignore_ascii_case(text, prefix) {
                return Some((level, rest));
            }
        }
    }
    None
}

fn strip_translated_prefix(text: &str) -> Option<&str> {
    TRANSLATED_PREFIXES
        .iter()
        .find_map(|prefix| strip_prefix_ignore_ascii_case(text, prefix).map(str::trim_start))
}

/// Translate diagnostic text independently of its optional trailing machine code.
#[must_use]
pub fn translate_diagnostic(language: &str, text: &str) -> String {
    let (message, code) = split_diagnostic_code(text.trim());
    let mut output = localization::translate(language, message);
    if let Some(code) = code {
        output.push_str(" [");
        output.push_str(code);
        output.push(']');
    }
    output
}

/// Parse a bracketed severity prefix (`[error]`, `[WARN]`, `[警告]`, etc.) and
/// translate the body, falling back to prefixed catalog entries when the
/// stripped body is not listed separately.
#[must_use]
pub fn translate_prefixed_diagnostic(
    language: &str,
    text: &str,
) -> Option<(DiagnosticLevel, String)> {
    let trimmed = text.trim();
    let (body_with_prefix, code) = split_diagnostic_code(trimmed);
    let (level, rest) = diagnostic_prefix(body_with_prefix)?;
    let rest = rest.trim_start();
    let mut translated = localization::translate(language, rest);
    let untranslated = !rest.is_empty() && translated == rest;
    if untranslated && Lang::from_code(language) != Lang::Zh {
        let full = localization::translate(language, body_with_prefix);
        if full != body_with_prefix {
            let stripped = strip_translated_prefix(&full).unwrap_or(&full);
            if !stripped.is_empty() {
                stripped.clone_into(&mut translated);
            }
        }
    }
    if let Some(code) = code {
        if !translated.is_empty() {
            translated.push(' ');
        }
        translated.push('[');
        translated.push_str(code);
        translated.push(']');
    }
    Some((level, translated))
}

fn localized_problem(language: &str, text: &str) -> String {
    if let Some((level, translated)) = translate_prefixed_diagnostic(language, text) {
        let lang = Lang::from_code(language);
        let marker_text = match level {
            DiagnosticLevel::Error => {
                phrase(lang, "[错误]", "[錯誤]", "[error]", "[エラー]", "[오류]")
            }
            DiagnosticLevel::Warning => {
                phrase(lang, "[警告]", "[警告]", "[warning]", "[警告]", "[경고]")
            }
            DiagnosticLevel::Info => phrase(lang, "[信息]", "[資訊]", "[info]", "[情報]", "[정보]"),
        };
        let mut output = marker_text.to_owned();
        if !translated.is_empty() {
            output.push(' ');
            output.push_str(&translated);
        }
        return output;
    }
    translate_diagnostic(language, text)
}

fn is_metric(text: &str) -> bool {
    text.starts_with("[METRIC] ")
}

/// True for the reproducible decoder/author noise every GUI hides.
#[must_use]
pub fn is_hidden_noise(text: &str) -> bool {
    let text = text.trim();
    HIDDEN_NOISE_PREFIXES
        .iter()
        .any(|prefix| text.starts_with(prefix))
}

/// True when `text` is a raw JSON payload, `[TASK]` wire line, or prefixed
/// JSON object/array that has no localized rendering and must never be shown
/// verbatim.
#[must_use]
pub fn is_unrendered_structured_payload(text: &str) -> bool {
    let text = text.trim();
    if text.starts_with('{') || text.starts_with(task_log::PREFIX) {
        return true;
    }
    let opener = if text.ends_with('}') {
        '{'
    } else if text.ends_with(']') {
        '['
    } else {
        return false;
    };
    text.match_indices(opener).any(|(index, _)| {
        serde_json::from_str::<Value>(&text[index..]).is_ok_and(|value| match value {
            Value::Object(_) => true,
            Value::Array(items) => {
                index == 0 || items.iter().any(|item| item.is_object() || item.is_array())
            }
            _ => false,
        })
    })
}

fn is_renderable_structured_event(text: &str) -> bool {
    task_log::parse(text).is_some() || batch_message("en", text).is_some()
}

/// True for lines that must never enter a GUI/diagnostic log ring.
///
/// Shared by every shell so noise filtering is not duplicated; real problem
/// lines are never classified as noise.
#[must_use]
pub fn is_diagnostic_noise(text: &str) -> bool {
    let text = text.trim();
    is_metric(text) || is_hidden_noise(text)
}

/// True for lines that should not enter the in-memory GUI log history.
///
/// Filters decoder/author chatter, high-frequency activity-only progress
/// updates (`[PCM]` / `PcmProgress`), and unrendered structured payloads
/// (`Finalized`, unknown/truncated JSON) while keeping real problem lines
/// and meaningful stage events.
#[must_use]
pub fn should_skip_log_buffer(text: &str) -> bool {
    let text = text.trim();
    text.is_empty()
        || is_diagnostic_noise(text)
        || activity_only(text)
        || (is_unrendered_structured_payload(text) && !is_renderable_structured_event(text))
}

/// True for lines the desktop summary pane drops before its rich messages run
/// (metrics and the repetitive author diagnostics).
#[must_use]
pub fn is_hidden_summary_header(text: &str) -> bool {
    let text = text.trim();
    is_metric(text)
        || text.starts_with("[menu-cover] oversized ")
        || text.starts_with("WARN: Button y coordinates are odd for button ")
}

/// True for lines the desktop summary pane drops after its rich messages ran.
#[must_use]
pub fn is_hidden_summary_detail(text: &str) -> bool {
    let text = text.trim();
    text.is_empty()
        || activity_only(text)
        || HIDDEN_SUMMARY_DETAIL_PREFIXES
            .iter()
            .any(|prefix| text.starts_with(prefix))
}

/// True for lines that must not replace the desktop or mobile activity line.
#[must_use]
pub fn is_hidden_activity(text: &str) -> bool {
    let text = text.trim();
    text.is_empty()
        || is_metric(text)
        || is_hidden_noise(text)
        || (is_unrendered_structured_payload(text) && !is_renderable_structured_event(text))
}

/// True for lines that belong to the readable task log.
#[must_use]
pub fn is_relevant_line(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && (SUMMARY_PREFIXES
            .iter()
            .any(|prefix| text.starts_with(prefix))
            || ACTIVITY_PREFIXES
                .iter()
                .any(|prefix| text.starts_with(prefix))
            || text.starts_with('{'))
}

/// True when a line may replace the desktop or mobile single-line activity summary.
#[must_use]
pub fn is_activity_relevant(text: &str) -> bool {
    let text = text.trim();
    ACTIVITY_PREFIXES
        .iter()
        .any(|prefix| text.starts_with(prefix))
        || text.starts_with('{')
}

/// Shared predicate for whether a raw log line should update the live single-line
/// task summary on Windows and Android so summary text stays in sync with logs.
#[must_use]
pub fn should_update_activity(text: &str) -> bool {
    let text = text.trim();
    !is_hidden_activity(text)
        && (activity_only(text) || is_activity_relevant(text) || problem(text))
}

/// True for the summary prefixes that stay readable in the desktop log pane.
#[must_use]
pub fn is_summary_prefix(text: &str) -> bool {
    let text = text.trim();
    SUMMARY_PREFIXES
        .iter()
        .any(|prefix| text.starts_with(prefix))
}

/// True for the multi-field log records the desktop activity line may show.
#[must_use]
pub fn activity_only(text: &str) -> bool {
    text.starts_with("[PCM] ")
        || (text.starts_with('{')
            && serde_json::from_str::<Value>(text)
                .is_ok_and(|value| value["Kind"] == "PcmProgress"))
}

/// True when a line reports a problem, independent of its source.
#[must_use]
pub fn problem(text: &str) -> bool {
    let text = text.trim();
    if is_metric(text) {
        return false;
    }
    if let Some(event) = task_log::parse(text) {
        return event.warning || event.action == "pcm_failed";
    }
    if text.starts_with('{')
        && let Ok(event) = serde_json::from_str::<Value>(text)
    {
        return match event.get("Kind").and_then(Value::as_str) {
            Some("PcmError") => true,
            Some("Detail") => event
                .get("Value")
                .and_then(Value::as_str)
                .is_some_and(problem),
            _ => false,
        };
    }
    let lower = text.to_ascii_lowercase();
    text.contains("VOLUME_ID_MISMATCH:")
        || text.starts_with(['?'])
        || text.starts_with("!!")
        || [
            "[err]",
            "[error]",
            "[fail]",
            "[fatal]",
            "[war]",
            "[warn]",
            "[warning]",
            "[警告]",
            "[错误]",
            "[錯誤]",
            "[失敗]",
            "warning:",
            "warn:",
            "[ffmpeg pcm]",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
        || lower
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|word| matches!(word, "error" | "failed" | "fatal" | "cannot"))
        || ["could not", "no such file", "not found"]
            .iter()
            .any(|phrase| lower.contains(phrase))
        || text.contains("失败")
        || text.contains("错误")
        || text.contains("失敗")
        || text.contains("錯誤")
}

/// One classified line from a single emitted log message.
///
/// `raw` keeps its original indentation because diagnostic continuation lines
/// are recognized from leading whitespace. `force_summary` is the effective
/// value stored by the desktop model: it is true for a forced status message
/// or a continuation line that belongs to an earlier problem heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ClassifiedLine<'a> {
    pub raw: &'a str,
    pub problem: bool,
    pub force_summary: bool,
    pub update_activity: bool,
    pub retain: bool,
}

/// Visit the lines of a callback or a block of raw log text. Return the number
/// of distinct problem headings. Indented detail belongs to its heading, and
/// a forced multi-line status is one event.
#[must_use]
pub fn classify_message<'a>(
    text: &'a str,
    force_problem: bool,
    force_summary: bool,
    mut visit: impl FnMut(ClassifiedLine<'a>),
) -> usize {
    let mut continuation = false;
    let mut problems = 0;
    for raw in text.split(['\r', '\n']) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !force_summary && is_diagnostic_noise(trimmed) {
            continue;
        }
        let follows_issue = continuation && (force_summary || raw.starts_with(char::is_whitespace));
        let issue = force_problem || follows_issue || problem(trimmed);
        if issue && !follows_issue {
            problems += 1;
        }
        continuation = issue;
        let activity = activity_only(trimmed);
        let unrendered =
            is_unrendered_structured_payload(trimmed) && !is_renderable_structured_event(trimmed);
        visit(ClassifiedLine {
            raw,
            problem: issue,
            force_summary: force_summary || follows_issue,
            update_activity: !follows_issue
                && !unrendered
                && (force_summary || issue || activity || is_activity_relevant(trimmed))
                && (!force_summary || !is_diagnostic_noise(trimmed)),
            retain: force_summary || issue || !(activity || unrendered),
        });
    }
    problems
}

/// Prepares a user search query for case-insensitive matching.
#[must_use]
pub fn normalize_search_query(query: &str) -> String {
    query.trim().to_lowercase()
}

/// Matches an already-lowercase line against a normalized query.
///
/// Callers that refresh a rendered line repeatedly can cache `folded_text`.
#[must_use]
pub fn search_matches_folded(
    problem: bool,
    folded_text: &str,
    normalized_query: &str,
    problems_only: bool,
) -> bool {
    (!problems_only || problem)
        && (normalized_query.is_empty() || folded_text.contains(normalized_query))
}

/// Matches one rendered log line using the shared search and filter rule.
#[must_use]
pub fn search_matches(problem: bool, text: &str, query: &str, problems_only: bool) -> bool {
    let query = normalize_search_query(query);
    search_matches_folded(problem, &text.to_lowercase(), &query, problems_only)
}

/// Filter a preformatted view without translating its history again.
#[must_use]
pub fn filter_log(text: &str, query: &str) -> String {
    let query = normalize_search_query(query);
    if query.is_empty() {
        return text.to_owned();
    }
    let mut output = String::new();
    for line in text.lines() {
        if search_matches_folded(false, &line.to_lowercase(), &query, false) {
            if !output.is_empty() {
                output.push('\n');
            }
            output.push_str(line);
        }
    }
    output
}

/// Result of formatting a whole multi-line task log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormattedLog {
    /// Every visible line, already localized and classified.
    pub text: String,
    /// Only the visible problem lines; GUIs use it for their problem filter.
    pub problem_text: String,
    pub problems: u64,
}
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "Keeps the complete five-language action table together"
)]
pub fn task_message(lang: Lang, raw: &str) -> Option<String> {
    let event = task_log::parse(raw)?;
    let c = event.current;
    let t = event.total;
    let n = &event.name;
    let d = &event.detail;
    let position = format!("{c}/{t}");
    let label = |zh, hant, en, ja, ko| phrase(lang, zh, hant, en, ja, ko);
    let base = match event.action.as_str() {
        "source_metadata" => format!(
            "{} {position}",
            label(
                "读取曲目信息：",
                "讀取曲目資訊：",
                "Reading track information:",
                "曲情報を読み込み中：",
                "트랙 정보 읽는 중:"
            )
        ),
        "source_decode" => format!(
            "{} {position}",
            label(
                "检查音源解码：",
                "檢查音源解碼：",
                "Checking source decoding:",
                "音源のデコードを確認中：",
                "음원 디코딩 확인 중:"
            )
        ),
        "source_result" => format!(
            "{} {position}",
            label(
                "整理音源检查结果：",
                "整理音源檢查結果：",
                "Processing source check results:",
                "音源の確認結果を整理中：",
                "음원 검사 결과 정리 중:"
            )
        ),
        "source_checked" => {
            return Some(format!(
                "{} {c}",
                label(
                    "音源检查完成，曲目数：",
                    "音源檢查完成，曲目數：",
                    "Source checks completed; tracks:",
                    "音源の確認完了、曲数：",
                    "음원 검사 완료; 트랙 수:"
                )
            ));
        }
        "disc_plan" => {
            return Some(match lang {
                Lang::Zh => format!("分盘规划完成：{c} 张光盘，共 {t} 首音轨。"),
                Lang::ZhHant => format!("分碟規劃完成：{c} 張光碟，共 {t} 首音軌。"),
                Lang::En => format!("Disc plan ready: {c} discs, {t} tracks."),
                Lang::Ja => format!("ディスク構成を作成しました：{c} 枚、計 {t} 曲。"),
                Lang::Ko => format!("디스크 구성 완료: 디스크 {c}개, 총 {t}곡."),
            });
        }
        "author_disc" => format!(
            "{} {position}",
            label(
                "制作光盘：",
                "製作光碟：",
                "Creating disc:",
                "ディスク作成中：",
                "디스크 제작 중:"
            )
        ),
        "author_audio" => format!(
            "{} {position}",
            label(
                "读取光盘音频：",
                "讀取光碟音訊：",
                "Reading disc audio:",
                "ディスク音声を読み込み中：",
                "디스크 오디오 읽는 중:"
            )
        ),
        "author_layout" => format!(
            "{} {position}",
            label(
                "分析音频布局，光盘：",
                "分析音訊佈局，光碟：",
                "Analyzing audio layout, disc:",
                "音声配置を解析中、ディスク：",
                "오디오 배치 분석 중, 디스크:"
            )
        ),
        "author_navigation" => format!(
            "{} {position}",
            label(
                "制作光盘导航：",
                "製作光碟導覽：",
                "Creating disc navigation:",
                "ディスクナビゲーションを作成中：",
                "디스크 탐색 정보 만드는 중:"
            )
        ),
        "author_stills" => format!(
            "{} {position}",
            label(
                "整理播放封面，光盘：",
                "整理播放封面，光碟：",
                "Preparing playback covers, disc:",
                "再生用カバーを準備中、ディスク：",
                "재생 표지 준비 중, 디스크:"
            )
        ),
        "author_iso" => format!(
            "{} {position}",
            label(
                "打包 ISO，光盘：",
                "打包 ISO，光碟：",
                "Writing ISO, disc:",
                "ISO を作成中、ディスク：",
                "ISO 기록 중, 디스크:"
            )
        ),
        "author_check_menu" => format!(
            "{} {position}",
            label(
                "检查已制作的菜单，光盘：",
                "檢查已製作的選單，光碟：",
                "Checking authored menus, disc:",
                "作成済みメニューを確認中、ディスク：",
                "제작된 메뉴 확인 중, 디스크:"
            )
        ),
        "publish_start" => {
            return Some(format!(
                "{} {d}",
                label(
                    "保存成品 ISO 到：",
                    "儲存成品 ISO 到：",
                    "Saving finished ISOs to:",
                    "完成 ISO の保存先：",
                    "완성된 ISO 저장 위치:"
                )
            ));
        }
        "published_iso" => {
            return Some(format!(
                "{} {position} · {n}",
                label(
                    "ISO 已保存：",
                    "ISO 已儲存：",
                    "ISO saved:",
                    "ISO を保存しました：",
                    "ISO 저장됨:"
                )
            ));
        }
        "published_directory" => {
            return Some(format!(
                "{} {d}",
                label(
                    "成品目录：",
                    "成品目錄：",
                    "Output folder:",
                    "出力フォルダー：",
                    "출력 폴더:"
                )
            ));
        }
        "verify_timeline" => {
            return Some(
                label(
                    "开始检查光盘音频时间线。",
                    "開始檢查光碟音訊時間線。",
                    "Checking disc audio timelines.",
                    "ディスク音声のタイムラインを確認します。",
                    "디스크 오디오 타임라인을 확인합니다.",
                )
                .into(),
            );
        }
        "verify_timeline_group" => format!(
            "{} {c}",
            label(
                "检查音频时间线，音轨组：",
                "檢查音訊時間線，音軌組：",
                "Checking audio timeline, group:",
                "音声タイムラインを確認中、グループ：",
                "오디오 타임라인 확인 중, 그룹:"
            )
        ),
        "verify_menu_disc" => format!(
            "{} {position}",
            label(
                "验证菜单，光盘：",
                "驗證選單，光碟：",
                "Verifying menus, disc:",
                "メニューを検証中、ディスク：",
                "메뉴 검증 중, 디스크:"
            )
        ),
        "verify_menu_page" => format!(
            "{} {position}",
            label(
                "验证菜单页：",
                "驗證選單頁：",
                "Verifying menu page:",
                "メニューページを検証中：",
                "메뉴 페이지 검증 중:"
            )
        ),
        "verify_audio_files" => {
            return Some(
                label(
                    "开始比对成盘音频与编码文件。",
                    "開始比對成盤音訊與編碼檔案。",
                    "Comparing authored audio with encoded files.",
                    "ディスク内音声とエンコード済みファイルを比較します。",
                    "제작된 오디오와 인코딩 파일을 비교합니다.",
                )
                .into(),
            );
        }
        "verify_audio_group" => format!(
            "{} {position}",
            label(
                "比对成盘音频，音轨组：",
                "比對成盤音訊，音軌組：",
                "Comparing authored audio, group:",
                "ディスク内音声を比較中、グループ：",
                "제작된 오디오 비교 중, 그룹:"
            )
        ),
        "verify_pcm_start" => {
            return Some(match lang {
                Lang::Zh => format!("开始完整音频对照：0/{t} 首，自动 {c} 路并行。"),
                Lang::ZhHant => format!("開始完整音訊對照：0/{t} 首，自動 {c} 路並行。"),
                Lang::En => {
                    format!("Starting full audio comparison: 0/{t} tracks, {c} automatic workers.")
                }
                Lang::Ja => format!("全音声の比較を開始：0/{t} 曲、自動 {c} 並列。"),
                Lang::Ko => format!("전체 오디오 비교 시작: 0/{t}곡, 자동 병렬 작업 {c}개."),
            });
        }
        "pcm_ok" => {
            return Some(format!(
                "{} {position} · {n} · {}",
                label("已校验：", "已校驗：", "Verified:", "検証済み：", "검증됨:"),
                label("一致", "一致", "match", "一致", "일치")
            ));
        }
        "pcm_failed" => {
            return Some(format!(
                "{} {position} · {n} · {} · {d}",
                label("已校验：", "已校驗：", "Verified:", "検証済み：", "검증됨:"),
                label("不一致", "不一致", "mismatch", "不一致", "불일치")
            ));
        }
        "oversized_summary" => {
            return Some(match lang {
                Lang::Zh => format!(
                    "第 {n} 张光盘有 {c} 条播放封面超过 2 MB 的提示；已继续制作，明细见详细日志。"
                ),
                Lang::ZhHant => format!(
                    "第 {n} 張光碟有 {c} 條播放封面超過 2 MB 的提示；已繼續製作，明細見詳細日誌。"
                ),
                Lang::En => format!(
                    "Disc {n}: {c} playback-cover size notices (over 2 MB). Creation continued; see the full log."
                ),
                Lang::Ja => format!(
                    "ディスク {n}：再生用カバーが 2 MB を超える通知 {c} 件。作成を続行しました。詳細ログを参照してください。"
                ),
                Lang::Ko => format!(
                    "디스크 {n}: 재생 표지가 2 MB를 초과한다는 알림 {c}개. 제작은 계속됩니다. 전체 로그를 확인하세요."
                ),
            });
        }
        "button_coordinates_seen" => {
            return Some(match lang {
                Lang::Zh => format!(
                    "第 {n} 张光盘：制盘工具报告菜单按钮坐标警告，详细日志已保留，稍后汇总。"
                ),
                Lang::ZhHant => format!(
                    "第 {n} 張光碟：光碟製作工具報告選單按鈕座標警告，詳細日誌已保留，稍後彙總。"
                ),
                Lang::En => format!(
                    "Disc {n}: the author reported menu button-coordinate warnings. Details are retained; a summary will follow."
                ),
                Lang::Ja => format!(
                    "ディスク {n}：メニューボタン座標の警告があります。詳細を保存し、後ほど集計します。"
                ),
                Lang::Ko => format!(
                    "디스크 {n}: 메뉴 버튼 좌표 경고가 보고되었습니다. 세부 정보는 보존되며 나중에 요약됩니다."
                ),
            });
        }
        "button_coordinates" => {
            return Some(match lang {
                Lang::Zh => format!(
                    "第 {n} 张光盘：菜单按钮坐标警告共 {c} 条，请结合成品校验和播放结果检查；可导出详细日志。"
                ),
                Lang::ZhHant => format!(
                    "第 {n} 張光碟：選單按鈕座標警告共 {c} 條，請結合成品校驗和播放結果檢查；可匯出詳細日誌。"
                ),
                Lang::En => format!(
                    "Disc {n}: {c} menu button-coordinate warnings. Review verification and playback results; export the full log for details."
                ),
                Lang::Ja => format!(
                    "ディスク {n}：メニューボタン座標の警告 {c} 件。検証結果と再生を確認してください。詳細ログを保存できます。"
                ),
                Lang::Ko => format!(
                    "디스크 {n}: 메뉴 버튼 좌표 경고 {c}개. 검증 및 재생 결과를 확인하세요. 전체 로그를 내보낼 수 있습니다."
                ),
            });
        }
        other => {
            // Unknown actions must stay visible: silently dropping them would
            // hide real progress from every GUI.
            let mut unknown = format!("{other} {position}");
            if !n.is_empty() {
                unknown.push_str(" · ");
                unknown.push_str(n);
            }
            if !d.is_empty() {
                unknown.push_str(" · ");
                unknown.push_str(d);
            }
            return Some(unknown);
        }
    };
    Some(if n.is_empty() {
        base
    } else {
        format!("{base} · {n}")
    })
}

fn batch_template(lang: Lang, kind: &str) -> Option<&'static str> {
    match (kind, lang) {
        ("Started", Lang::Zh) => Some("开始处理：{0}"),
        ("Started", Lang::ZhHant) => Some("開始處理：{0}"),
        ("Started", Lang::En) => Some("Processing: {0}"),
        ("Started", Lang::Ja) => Some("処理を開始：{0}"),
        ("Started", Lang::Ko) => Some("처리 중: {0}"),
        ("PcmStarted", Lang::Zh) => Some("正在准备音频：{0}"),
        ("PcmStarted", Lang::ZhHant) => Some("正在準備音訊：{0}"),
        ("PcmStarted", Lang::En) => Some("Preparing audio: {0}"),
        ("PcmStarted", Lang::Ja) => Some("音声を準備中：{0}"),
        ("PcmStarted", Lang::Ko) => Some("오디오 준비 중: {0}"),
        ("PcmProgress", Lang::Zh) => Some("正在准备音频：{0}（{1}%）"),
        ("PcmProgress", Lang::ZhHant) => Some("正在準備音訊：{0}（{1}%）"),
        ("PcmProgress", Lang::En) => Some("Preparing audio: {0} ({1}%)"),
        ("PcmProgress", Lang::Ja) => Some("音声を準備中：{0}（{1}%）"),
        ("PcmProgress", Lang::Ko) => Some("오디오 준비 중: {0} ({1}%)"),
        ("PcmFinished", Lang::Zh) => Some("音频准备完成，开始 MLP 编码：{0}"),
        ("PcmFinished", Lang::ZhHant) => Some("音訊準備完成，開始 MLP 編碼：{0}"),
        ("PcmFinished", Lang::En) => Some("Audio ready. Starting MLP encoding: {0}"),
        ("PcmFinished", Lang::Ja) => Some("音声の準備完了。MLP エンコードを開始：{0}"),
        ("PcmFinished", Lang::Ko) => Some("오디오 준비 완료. MLP 인코딩 시작: {0}"),
        ("Encoded", Lang::Zh) => Some("MLP 编码完成：{0}；{1} Hz / {2} 位 / {3} 声道，{4} 字节"),
        ("Encoded", Lang::ZhHant) => {
            Some("MLP 編碼完成：{0}；{1} Hz / {2} 位 / {3} 聲道，{4} 位元組")
        }
        ("Encoded", Lang::En) => {
            Some("MLP encoding completed: {0}; {1} Hz / {2} bit / {3} channels, {4} bytes")
        }
        ("Encoded", Lang::Ja) => {
            Some("MLP エンコード完了：{0}；{1} Hz / {2} ビット / {3} チャンネル、{4} バイト")
        }
        ("Encoded", Lang::Ko) => {
            Some("MLP 인코딩 완료: {0}; {1} Hz / {2}비트 / {3}채널, {4}바이트")
        }
        ("PcmError", Lang::Zh) => Some("音频转换提示：{0}；{1}"),
        ("PcmError", Lang::ZhHant) => Some("音訊轉換提示：{0}；{1}"),
        ("PcmError", Lang::En) => Some("Audio conversion message: {0}; {1}"),
        ("PcmError", Lang::Ja) => Some("音声変換メッセージ：{0}；{1}"),
        ("PcmError", Lang::Ko) => Some("오디오 변환 메시지: {0}; {1}"),
        _ => None,
    }
}

fn localize_detail_default(language: &str, detail: &str) -> String {
    let trimmed = detail.trim();
    if trimmed.is_empty() || is_unrendered_structured_payload(trimmed) {
        return String::new();
    }
    localization::translate(language, trimmed)
}

/// Renders a batch (`{"Kind":...}`) media event for the readable log.
///
/// Returns `None` when the line is not a known batch event, so callers keep
/// classifying it. Unknown kinds are classified, never silently dropped.
#[must_use]
pub fn batch_message(language: &str, raw: &str) -> Option<String> {
    batch_message_with(language, raw, localize_detail_default)
}

/// [`batch_message`] with a caller-supplied detail localizer (the desktop shell
/// keeps its richer detail table without duplicating the event templates).
#[must_use]
pub fn batch_message_with(
    language: &str,
    raw: &str,
    localize_detail: fn(&str, &str) -> String,
) -> Option<String> {
    if !raw.starts_with('{') {
        return None;
    }
    let value: Value = serde_json::from_str(raw).ok()?;
    let name = value.get("Name")?.as_str()?;
    let detail = value.get("Value").unwrap_or(&Value::Null);
    let kind = value.get("Kind")?.as_str()?;
    if kind == "Detail" {
        let localized = localize_detail(language, detail.as_str().unwrap_or_default());
        let trimmed = localized.trim();
        if trimmed.is_empty() {
            return None;
        }
        return Some(format!("{name}: {trimmed}"));
    }
    let lang = Lang::from_code(language);
    let template = batch_template(lang, kind)?;
    let mut result = template.to_owned();
    match kind {
        "Encoded" => {
            for (index, field) in ["Rate", "Bits", "Channels", "Bytes"].iter().enumerate() {
                result = result.replace(
                    &format!("{{{}}}", index + 1),
                    &detail
                        .get(field)
                        .map_or_else(|| "?".into(), Value::to_string),
                );
            }
        }
        "PcmProgress" => {
            result = result.replace(
                "{1}",
                &detail
                    .as_i64()
                    .map_or_else(|| "?".into(), |value| value.clamp(0, 100).to_string()),
            );
        }
        "PcmError" => {
            result = result.replace(
                "{1}",
                &localize_detail(language, detail.as_str().unwrap_or_default()),
            );
        }
        _ => {}
    }
    // Substitute track names last so user data containing braces stays verbatim.
    Some(result.replace("{0}", name))
}

/// Renders one raw log line for the readable task log.
///
/// Returns an empty string when the line is hidden. Unknown `[TASK]` actions are
/// rendered by [`task_message`] instead of disappearing.
#[must_use]
pub fn render_line(language: &str, raw: &str) -> String {
    render_line_with_problem(language, raw, || problem(raw))
}

fn render_line_with_problem(
    language: &str,
    raw: &str,
    is_problem: impl FnOnce() -> bool,
) -> String {
    let text = raw.trim();
    if text.is_empty() || is_metric(text) {
        return String::new();
    }
    if let Some(message) = task_message(Lang::from_code(language), text) {
        return message;
    }
    if let Some(message) = batch_message(language, text) {
        return message;
    }
    if let Some(message) = space_message(Lang::from_code(language), text) {
        return message;
    }
    // A structured event that cannot be parsed (for example a truncated wire
    // line) must never be shown verbatim: hide it instead of leaking raw JSON.
    if is_unrendered_structured_payload(text) {
        return String::new();
    }
    if is_hidden_noise(text) || is_hidden_summary_header(text) || is_hidden_summary_detail(text) {
        return String::new();
    }
    if is_problem() || is_relevant_line(text) {
        return localized_problem(language, text);
    }
    String::new()
}

/// Formats a whole multi-line log for a GUI and counts problem events.
///
/// Classification uses the same rules as [`classify_message`]. Flat logs count
/// an indented continuation as part of its preceding problem heading instead of
/// as a separate error, while two independent error headings remain two events.
#[must_use]
pub fn format_log(language: &str, raw: &str) -> FormattedLog {
    let mut rendered = Vec::new();
    let mut problem_lines = Vec::new();
    let problems = classify_message(raw, false, false, |line| {
        if !line.retain {
            return;
        }
        let text = render_line_with_problem(language, line.raw, || line.problem);
        if text.is_empty() {
            return;
        }
        if line.problem {
            problem_lines.push(text.clone());
        }
        rendered.push(text);
    });
    FormattedLog {
        text: rendered.join("\n"),
        problem_text: problem_lines.join("\n"),
        problems: problems as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(action: &str, name: &str, detail: &str) -> String {
        task_log::Event {
            action: action.into(),
            current: 2,
            total: 5,
            name: name.into(),
            detail: detail.into(),
            warning: false,
        }
        .pipe(|event| {
            format!(
                "{}{}",
                task_log::PREFIX,
                serde_json::to_string(&event).unwrap()
            )
        })
    }

    trait Pipe: Sized {
        fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
            f(self)
        }
    }
    impl Pipe for task_log::Event {}

    #[test]
    fn known_task_actions_are_localized_for_every_gui_language() {
        let raw = task("author_iso", "", "");
        let expected = [
            ("zh-CN", "打包 ISO，光盘： 2/5"),
            ("zh-TW", "打包 ISO，光碟： 2/5"),
            ("en", "Writing ISO, disc: 2/5"),
            ("ja", "ISO を作成中、ディスク： 2/5"),
            ("ko", "ISO 기록 중, 디스크: 2/5"),
        ];
        for (language, text) in expected {
            assert_eq!(render_line(language, &raw), text, "{language}");
        }
    }

    #[test]
    fn unknown_task_actions_are_rendered_not_dropped() {
        let raw = task("brand_new_stage", "track.flac", "extra detail");
        for language in ["zh-CN", "zh-TW", "en", "ja", "ko", "unknown-code"] {
            let rendered = render_line(language, &raw);
            assert!(
                rendered.contains("brand_new_stage 2/5"),
                "{language}: {rendered}"
            );
            assert!(rendered.contains("track.flac"), "{language}: {rendered}");
            assert!(rendered.contains("extra detail"), "{language}: {rendered}");
        }
    }

    #[test]
    fn truncated_structured_events_never_leak_raw_json() {
        for raw in [
            r#"[TASK] {"Action":"disc_plan","Current":2,"Total":149,"Name":"","Detail":"","Warn"#,
            r#"{"Kind":"Encoded","Name":"track.flac","Value":{"Rate":48000"#,
        ] {
            assert_eq!(render_line("zh-CN", raw), "", "{raw}");
        }
        let formatted = format_log("zh-CN", "out_time_us=1\n{\"Kind\":\"Encoded\"");
        assert_eq!(formatted.text, "");
        assert_eq!(formatted.problems, 0);
    }

    #[test]
    fn decoder_noise_and_metrics_stay_hidden() {
        for hidden in [
            "[METRIC] speed=1",
            "out_time_us=5000000",
            "Number of samples: 48000",
            "[menu-cover] oversized 3",
            "WARN: Button y coordinates are odd for button 1",
            "[debug] noise",
            "[MLP] 临时目录: C:\\tmp",
            "",
        ] {
            assert_eq!(render_line("en", hidden), "", "{hidden}");
        }
    }

    #[test]
    fn structured_payloads_with_a_human_prefix_are_hidden() {
        assert_eq!(
            render_line("zh-CN", "track: {\"Kind\":\"Finalized\",\"Track\":1}"),
            ""
        );
        assert_eq!(
            render_line("zh-CN", "[author] {\"Kind\":\"Finalized\",\"Track\":1}"),
            ""
        );
        assert_eq!(
            render_line(
                "zh-CN",
                r#"{"Kind":"Detail","Name":"track","Value":"{\"Kind\":\"Finalized\"}"}"#
            ),
            ""
        );
        assert_eq!(render_line("en", "verify: [{\"event\":\"done\"}]"), "");
        assert_eq!(
            render_line("en", "[verify] complete 1 discs 1 tracks ok"),
            "[verify] complete 1 discs 1 tracks ok"
        );
        assert_eq!(
            render_line("zh-CN", "[错误] 音频校验失败 [123]"),
            "[错误] 音频校验失败 [123]"
        );
    }

    #[test]
    fn core_diagnostics_translate_body_and_preserve_the_code() {
        let raw = "[错误] 处理超时。请检查音源和工具状态；可导出详细日志排查。 [MLP_TIMEOUT]";
        for (language, prefix) in [
            ("zh-CN", "[错误]"),
            ("zh-TW", "[錯誤]"),
            ("en", "[error]"),
            ("ja", "[エラー]"),
            ("ko", "[오류]"),
        ] {
            let rendered = render_line(language, raw);
            assert!(rendered.starts_with(prefix), "{language}: {rendered}");
            assert!(
                rendered.ends_with(" [MLP_TIMEOUT]"),
                "{language}: {rendered}"
            );
            if language != "zh-CN" {
                assert!(!rendered.contains("处理超时"), "{language}: {rendered}");
            }
        }

        let info = render_line("en", "[信息] 指定的 MLP 元数据上下文文件不存在。 [CTX_01]");
        assert!(info.starts_with("[info] "), "{info}");
        assert_eq!(info.matches('[').count(), 2, "{info}");
        assert!(info.ends_with(" [CTX_01]"), "{info}");
        assert!(!info.contains("元数据"), "{info}");
        let formatted = format_log("en", raw);
        assert_eq!(formatted.problems, 1);
        assert_eq!(formatted.problem_text, render_line("en", raw));
    }

    #[test]
    fn traditional_task_text_uses_traditional_terms() {
        assert_eq!(
            render_line("zh-TW", &task("author_disc", "", "")),
            "製作光碟： 2/5"
        );
        assert_eq!(
            render_line("zh-TW", &task("author_check_menu", "", "")),
            "檢查已製作的選單，光碟： 2/5"
        );
        assert_eq!(
            render_line("zh-TW", &task("verify_pcm_start", "", "")),
            "開始完整音訊對照：0/5 首，自動 2 路並行。"
        );
    }

    #[test]
    fn buffer_and_activity_filters_hide_json_and_high_frequency_progress() {
        let finalized = r#"{"Kind":"Finalized","Track":0,"Name":"song.flac","Value":null}"#;
        let progress = r#"{"Kind":"PcmProgress","Name":"song.flac","Value":50}"#;
        let encoded = r#"{"Kind":"Encoded","Name":"song.flac","Value":{"Rate":48000,"Bits":24,"Channels":2,"Bytes":123}}"#;
        let pcm_err = r#"{"Kind":"PcmError","Name":"song.flac","Value":"bad frame"}"#;
        let truncated_task = r#"[TASK] {"Action":"disc_plan""#;
        let valid_task = task("disc_plan", "", "");

        for skipped in [
            "",
            "out_time_us=123",
            "[METRIC] speed=1",
            "WARN: Button y coordinates are odd for button 1",
            "[PCM] 50%",
            progress,
            finalized,
            r#"{"Bytes":123}"#,
            r#"[author] {"Kind":"Finalized","Track":0}"#,
            truncated_task,
        ] {
            assert!(should_skip_log_buffer(skipped), "{skipped}");
        }
        for kept in [
            encoded,
            pcm_err,
            valid_task.as_str(),
            "[space] C:\\: MLP 编码输出, required 1 B, available 2 B",
            "[error] decode failed",
            "frame=1 speed=1",
        ] {
            assert!(!should_skip_log_buffer(kept), "{kept}");
        }

        assert!(!is_hidden_activity(progress));
        assert!(!is_hidden_activity(&valid_task));
        assert!(is_hidden_activity(finalized));
        assert!(is_hidden_activity(truncated_task));
        assert!(is_hidden_activity(
            r#"[author] {"Kind":"Finalized","Track":0}"#
        ));
        for active in [
            progress,
            &valid_task,
            "[MLP-CHECK] progress 3/10 Track",
            "[MLP-PROGRESS] 4/10",
            "[menu-cover] background 1/4 Album",
            "[menu] Authoring 31 menu page(s)",
            "[author] disc 1",
            "[verify] complete 2 discs 149 tracks ok",
            "[error] decoder failed",
        ] {
            assert!(
                should_update_activity(active),
                "expected activity: {active}"
            );
        }
        assert!(!should_update_activity(finalized));
        assert!(!should_update_activity(truncated_task));
        assert!(!should_update_activity("out_time_us=1234"));
        assert!(!should_update_activity(
            "[space] /data: MLP 编码输出, required 100 B, available 200 B"
        ));
    }

    #[test]
    fn space_checks_render_identically_on_every_gui() {
        let raw = "[space] C:\\: MLP 编码输出, required 1073741824 B, available 2147483648 B";
        for (language, expected) in [
            (
                "zh-CN",
                "空间检查 · C:\\ · MLP 编码输出：预计需要 1.00 GiB，可用 2.00 GiB。",
            ),
            (
                "en",
                "Space check · C:\\ · MLP encoding output: estimated 1.00 GiB, available 2.00 GiB.",
            ),
        ] {
            assert_eq!(render_line(language, raw), expected, "{language}");
        }
        assert_eq!(
            render_line(
                "en",
                "[space] C:\\: author 中间产物与暂存 ISO + 成品 ISO 集合, required 1 B, available unknown"
            ),
            "Space check · C:\\ · Authoring temporary files and finished ISOs: estimated 0.00 GiB, available unknown."
        );
        assert!(!is_diagnostic_noise(raw));
        assert!(space_message(Lang::En, "[space] broken").is_none());
    }
    #[test]
    fn batch_events_use_the_shared_templates() {
        let encoded = r#"{"Kind":"Encoded","Name":"track.flac","Value":{"Rate":48000,"Bits":24,"Channels":2,"Bytes":12345}}"#;
        assert_eq!(
            render_line("en", encoded),
            "MLP encoding completed: track.flac; 48000 Hz / 24 bit / 2 channels, 12345 bytes"
        );
        let progress = r#"{"Kind":"PcmProgress","Name":"track.flac","Value":50}"#;
        assert_eq!(
            render_line("ko", progress),
            "오디오 준비 중: track.flac (50%)"
        );
        let detail = r#"{"Kind":"Detail","Name":"track.flac","Value":"Found 3 audio files"}"#;
        assert!(render_line("en", detail).starts_with("track.flac: "));
    }

    #[test]
    fn batch_detail_localizer_can_be_supplied_by_the_shell() {
        fn upper(_language: &str, detail: &str) -> String {
            detail.to_uppercase()
        }
        let detail = r#"{"Kind":"Detail","Name":"n","Value":"abc"}"#;
        assert_eq!(
            batch_message_with("en", detail, upper).as_deref(),
            Some("n: ABC")
        );
    }

    #[test]
    fn problem_lines_are_detected_from_every_source() {
        assert!(problem("[error] failed to decode"));
        assert!(problem("[警告] something"));
        assert!(problem(r#"{"Kind":"PcmError","Name":"n","Value":"bad"}"#));
        assert!(problem(&task("pcm_failed", "n", "mismatch")));
        assert!(!problem("[info] fine"));
        assert!(!problem("[METRIC] speed=1"));
        assert!(problem("failed to open"));
    }

    #[test]
    fn whole_log_formatting_hides_noise_and_counts_problems() {
        let log = [
            "out_time_us=1",
            "[error] decode failed",
            task("verify_audio_files", "", "").as_str(),
            "[METRIC] speed=2",
            "成品：D:\\out",
        ]
        .join("\n");
        let formatted = format_log("zh-CN", &log);
        assert_eq!(formatted.problems, 1);
        assert!(!formatted.text.contains("out_time_us"));
        assert!(!formatted.text.contains("[METRIC]"));
        assert!(formatted.text.contains("[错误]"));
        assert!(
            formatted.text.contains("开始比对成盘音频与编码文件。"),
            "{}",
            formatted.text
        );
        assert!(formatted.problem_text.contains("[错误]"));
        assert!(!formatted.problem_text.contains("开始比对成盘音频"));
    }

    #[test]
    fn prefixed_catalog_warnings_and_errors_stay_translated() {
        let warning = "[警告] 续跑记录无法读取，将重新出盘: corrupt JSON";
        for lang in ["en", "zh-TW", "ja", "ko"] {
            let rendered = render_line(lang, warning);
            assert!(
                !rendered.contains("续跑记录无法读取"),
                "{lang} leaked Simplified Chinese: {rendered}"
            );
            assert!(rendered.contains("corrupt JSON"), "{lang}: {rendered}");
        }
        let cache_warning = "[警告] 准备缓存写入失败: disk full";
        assert!(
            render_line("en", cache_warning).contains("disk full")
                && !render_line("en", cache_warning).contains("准备缓存写入失败")
        );
    }

    #[test]
    fn classify_message_shares_multiline_problem_and_activity_rules() {
        let text = "[FAIL] Missing track\r\n    decoder failed\r\n\r\n    D:/album/song.flac\n    expected 24 bit";
        let mut lines = Vec::new();
        let count = classify_message(text, false, false, |line| {
            lines.push((
                line.raw.to_owned(),
                line.problem,
                line.force_summary,
                line.update_activity,
                line.retain,
            ));
        });
        assert_eq!(count, 1);
        assert_eq!(
            lines,
            vec![
                ("[FAIL] Missing track".into(), true, false, true, true),
                ("    decoder failed".into(), true, true, false, true),
                ("    D:/album/song.flac".into(), true, true, false, true),
                ("    expected 24 bit".into(), true, true, false, true),
            ]
        );

        let mut activity = Vec::new();
        assert_eq!(
            1,
            classify_message("One error\nAnother error", true, true, |line| {
                activity.push((line.problem, line.force_summary, line.update_activity));
            })
        );
        assert_eq!(activity, vec![(true, true, true), (true, true, false)]);

        let mut status = Vec::new();
        assert_eq!(
            0,
            classify_message("Ready\nout_time_us=1", false, true, |line| {
                status.push((line.problem, line.update_activity, line.retain));
            })
        );
        assert_eq!(status, vec![(false, true, true), (false, false, true)]);
    }

    #[test]
    fn classify_message_drops_noise_without_affecting_real_events() {
        let mut lines = Vec::new();
        let count = classify_message(
            "normal frame\nout_time_us=1\n{\"Kind\":\"PcmProgress\",\"Value\":50}",
            false,
            false,
            |line| {
                lines.push((
                    line.raw.to_owned(),
                    line.problem,
                    line.update_activity,
                    line.retain,
                ));
            },
        );
        assert_eq!(count, 0);
        assert_eq!(
            lines,
            vec![
                ("normal frame".into(), false, false, true),
                (
                    r#"{"Kind":"PcmProgress","Value":50}"#.into(),
                    false,
                    false,
                    false,
                ),
            ]
        );
        assert_eq!(
            0,
            classify_message("\n   \r\n", true, true, |_| panic!("blank lines"))
        );
    }

    #[test]
    fn format_log_counts_problem_events_identically_in_every_language() {
        let raw = "[FAIL] Missing track\r\n    decoder failed\r\n    [METRIC] speed=1\r\n\r\n    D:/album/song.flac\n    expected 24 bit\n[警告] corrupt JSON\n\n[错误] verify failed [VERIFY_1]\nout_time_us=1";
        for language in ["zh-CN", "zh-TW", "en", "ja", "ko"] {
            let formatted = format_log(language, raw);
            assert_eq!(formatted.problems, 3, "{language}");
            assert!(formatted.text.contains("decoder failed"), "{language}");
            assert!(formatted.text.contains("song.flac"), "{language}");
            assert!(formatted.text.contains("24 bit"), "{language}");
            assert!(formatted.text.contains("VERIFY_1"), "{language}");
            assert!(
                formatted.problem_text.contains("decoder failed"),
                "{language}"
            );
            assert!(formatted.problem_text.contains("song.flac"), "{language}");
            assert!(
                formatted.problem_text.contains("corrupt JSON"),
                "{language}"
            );
            assert!(
                formatted.problem_text.contains("verify failed"),
                "{language}"
            );
            assert!(!formatted.text.contains("[METRIC]"), "{language}");
            assert!(!formatted.text.contains("out_time_us="), "{language}");
        }
    }

    #[test]
    fn shared_log_search_normalizes_case_and_honors_problem_filter() {
        assert_eq!(normalize_search_query("  SONG  "), "song");
        assert_eq!(normalize_search_query("\t"), "");
        assert!(!search_matches(
            false,
            "12:00:00  ERROR: 歌曲.flac",
            " song ",
            false
        ));
        assert!(search_matches(
            true,
            "12:00:00  ERROR: 歌曲.flac",
            "歌曲",
            true
        ));
        assert!(!search_matches(false, "12:00:00  normal", "正常", true));
        assert!(search_matches(true, "Échec du fichier", "échec", false));
        assert!(search_matches_folded(
            false,
            "12:00:00  normal line",
            "line",
            false
        ));
        assert!(!search_matches_folded(false, "normal line", "", true));
        assert!(search_matches_folded(true, "error line", "", true));
        assert!(search_matches(true, "error line", " ", false));
    }

    #[test]
    fn language_codes_fall_back_to_english() {
        assert_eq!(Lang::from_code(""), Lang::En);
        assert_eq!(Lang::from_code("fr"), Lang::En);
        assert_eq!(Lang::from_code("zh-TW"), Lang::ZhHant);
        assert_eq!(Lang::from_code("ja-JP"), Lang::Ja);
    }
}
