use std::{
    env,
    fmt::Write as _,
    fs,
    io::{BufWriter, Write as _},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    i18n::{Lang, tr},
    native,
};
use dvda_core::localization;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LogLine {
    pub raw: String,
    pub problem: bool,
    pub timestamp: String,
    pub force_summary: bool,
}

struct RenderedCache {
    lang: Lang,
    detail: bool,
    problems_only: bool,
    generation: u64,
    rendered_count: usize,
    output: String,
}

pub(crate) struct LogStore {
    lines: Vec<LogLine>,
    file: Option<(BufWriter<fs::File>, PathBuf)>,
    pub problem_count: usize,
    pub activity: String,
    generation: u64,
    render_revision: u64,
    render_cache: Option<RenderedCache>,
}

impl Drop for LogStore {
    fn drop(&mut self) {
        self.flush();
    }
}

impl LogStore {
    pub(crate) fn new() -> Self {
        Self {
            lines: Vec::new(),
            file: None,
            problem_count: 0,
            activity: String::new(),
            generation: 0,
            render_revision: 0,
            render_cache: None,
        }
    }

    pub(crate) fn ensure_file(&mut self) -> Result<(), String> {
        if self.file.is_some() {
            return Ok(());
        }
        let (file, path) = open_session_log().map_err(|error| error.to_string())?;
        self.file = Some((BufWriter::with_capacity(16 * 1024, file), path));
        Ok(())
    }

    pub(crate) fn flush(&mut self) {
        if let Some((file, _)) = &mut self.file {
            let _ = file.flush();
        }
    }

    pub(crate) fn clear(&mut self) {
        self.lines.clear();
        self.problem_count = 0;
        self.activity.clear();
        self.generation = self.generation.wrapping_add(1);
        self.render_revision = self.render_revision.wrapping_add(1);
        self.render_cache = None;
    }

    pub(crate) fn push(&mut self, text: &str) {
        self.push_inner(text, false, false);
    }

    pub(crate) fn push_status(&mut self, text: &str, problem: bool) {
        self.push_inner(text, problem, true);
    }

    fn push_inner(&mut self, text: &str, problem: bool, force_summary: bool) {
        let (hour, minute, second) = native::local_time();
        let timestamp = format!("{hour:02}:{minute:02}:{second:02}");
        for raw in text.split(['\r', '\n']).filter(|line| !line.is_empty()) {
            let diagnostic_noise = !force_summary && dvda_core::log_view::is_diagnostic_noise(raw);
            let problem = problem || (!diagnostic_noise && dvda_core::log_view::problem(raw));
            if let Some((file, _)) = &mut self.file
                && writeln!(file, "[{timestamp}] {raw}")
                    .and_then(|()| if problem { file.flush() } else { Ok(()) })
                    .is_err()
            {
                self.file = None;
            }
            self.problem_count += usize::from(problem);
            if (force_summary || problem || dvda_core::log_view::should_update_activity(raw))
                && !dvda_core::log_view::is_hidden_activity(raw)
            {
                raw.clone_into(&mut self.activity);
            }
            if !force_summary && !problem && dvda_core::log_view::should_skip_log_buffer(raw) {
                continue;
            }
            self.lines.push(LogLine {
                raw: raw.to_owned(),
                problem,
                timestamp: timestamp.clone(),
                force_summary,
            });
        }
    }

    #[cfg(test)]
    pub(crate) fn render(&mut self, lang: Lang, detail: bool, problems_only: bool) -> &str {
        self.render_with_revision(lang, detail, problems_only).0
    }

    pub(crate) fn render_with_revision(
        &mut self,
        lang: Lang,
        detail: bool,
        problems_only: bool,
    ) -> (&str, u64) {
        let total = self.lines.len();
        let generation = self.generation;
        let mut changed = false;
        let cache = self.render_cache.get_or_insert_with(|| {
            changed = true;
            RenderedCache {
                lang,
                detail,
                problems_only,
                generation: generation.wrapping_sub(1),
                rendered_count: 0,
                output: String::new(),
            }
        });
        if cache.lang != lang
            || cache.detail != detail
            || cache.problems_only != problems_only
            || cache.generation != generation
            || cache.rendered_count > total
        {
            let prev_empty = cache.output.is_empty();
            cache.lang = lang;
            cache.detail = detail;
            cache.problems_only = problems_only;
            cache.generation = generation;
            cache.rendered_count = 0;
            cache.output.clear();
            if !prev_empty {
                changed = true;
            }
        }
        let before_len = cache.output.len();
        for line in self.lines.iter().skip(cache.rendered_count) {
            append_rendered_line(&mut cache.output, lang, detail, problems_only, line);
        }
        cache.rendered_count = total;
        if cache.output.len() != before_len {
            changed = true;
        }
        if changed {
            self.render_revision = self.render_revision.wrapping_add(1);
        }
        (&cache.output, self.render_revision)
    }

    pub(crate) fn activity_text(&self, lang: Lang) -> String {
        let rendered = dvda_core::log_view::render_line(lang.code(), &self.activity);
        if !rendered.is_empty() {
            return rendered;
        }
        localized_detail(lang, &self.activity)
    }

    pub(crate) fn export_to(&mut self, destination: &Path) -> Result<(), String> {
        if let Some((file, source)) = &mut self.file {
            file.flush().map_err(|error| error.to_string())?;
            if same_path(source, destination) {
                return Err("The active session log cannot be overwritten".into());
            }
            fs::copy(source, destination).map_err(|error| error.to_string())?;
        } else {
            let mut output = String::new();
            for line in &self.lines {
                let _ = write!(output, "[{}] {}\r\n", line.timestamp, line.raw);
            }
            fs::write(destination, output).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn lines(&self) -> &[LogLine] {
        &self.lines
    }
}

fn append_rendered_line(
    output: &mut String,
    lang: Lang,
    detail: bool,
    problems_only: bool,
    line: &LogLine,
) {
    if problems_only && !line.problem {
        return;
    }
    let text = if detail {
        localized_detail(lang, &line.raw)
    } else {
        summary(lang, line)
    };
    if text.is_empty() {
        return;
    }
    output.push_str(&line.timestamp);
    output.push_str("  ");
    output.push_str(&text);
    output.push('\n');
}

fn summary(lang: Lang, line: &LogLine) -> String {
    let rendered = dvda_core::log_view::render_line(lang.code(), &line.raw);
    if !rendered.is_empty() {
        return rendered;
    }
    if line.force_summary {
        return localized_detail(lang, &line.raw);
    }
    String::new()
}

pub(crate) fn localized_detail(lang: Lang, text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    if text.contains("Source preparation cancelled") {
        return tr(lang, "source_preparation_cancelled").to_owned();
    }
    if let Some(event) = dvda_core::task_log::parse(text)
        && let Some(message) = dvda_core::log_view::task_message(
            dvda_core::log_view::Lang::from_code(lang.code()),
            text,
        )
    {
        return if event.detail.is_empty() {
            message
        } else {
            format!("{message} · {}", event.detail)
        };
    }
    if let Some(message) =
        dvda_core::log_view::batch_message_with(lang.code(), text, |language, detail| {
            localized_detail(Lang::from_code(language), detail)
        })
    {
        return message;
    }
    if let Some(message) =
        dvda_core::log_view::space_message(dvda_core::log_view::Lang::from_code(lang.code()), text)
    {
        return message;
    }
    if dvda_core::log_view::is_unrendered_structured_payload(text) {
        return String::new();
    }
    for prefix in ["[FAIL] ", "[WARN] ", "[WAR] "] {
        if let Some(message) = text.strip_prefix(prefix) {
            return format!("{prefix}{}", localization::translate(lang.code(), message));
        }
    }
    for (prefix, key) in [
        ("[警告] ", "log_warning_prefix"),
        ("[错误] ", "log_error_prefix"),
        ("[信息] ", ""),
    ] {
        if let Some(tail) = text.strip_prefix(prefix) {
            let (message, code) = tail
                .rsplit_once(" [")
                .filter(|(_, code)| code.ends_with(']'))
                .map(|(message, code)| (message, format!(" [{code}")))
                .unwrap_or((tail, String::new()));
            return format!(
                "{}{}{}",
                tr(lang, key),
                localization::translate(lang.code(), message),
                code
            );
        }
    }
    for key in [
        "ready",
        "ready_hint",
        "loaded",
        "done",
        "failed",
        "cancelled",
        "stopping",
        "started_build",
    ] {
        if [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko]
            .iter()
            .any(|source| tr(*source, key) == text)
        {
            return tr(lang, key).into();
        }
    }
    localization::translate(lang.code(), text)
}

pub(crate) fn open_session_log() -> std::io::Result<(fs::File, PathBuf)> {
    let primary = dvda_core::app::default_profile_path()
        .parent()
        .ok_or_else(|| std::io::Error::other("Missing application directory"))?
        .to_owned();
    match open_session_log_in(&primary) {
        Ok(opened) => Ok(opened),
        Err(primary_error) => {
            let Some(local_app_data) = env::var_os("LOCALAPPDATA") else {
                return Err(primary_error);
            };
            let fallback = PathBuf::from(local_app_data)
                .join("DVD-Audio Maker")
                .join("logs");
            fs::create_dir_all(&fallback)?;
            open_session_log_in(&fallback)
        }
    }
}

fn open_session_log_in(root: &Path) -> std::io::Result<(fs::File, PathBuf)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = root.join(format!(
        "gui-{timestamp}-{}-{}.log",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let file = fs::OpenOptions::new()
        .write(true)
        .read(true)
        .create_new(true)
        .open(&path)?;
    let _ = prune_session_logs(root, &path);
    Ok((file, path))
}

fn prune_session_logs(root: &Path, current: &Path) -> std::io::Result<()> {
    let mut previous = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(identifier) = name
            .strip_prefix("gui-")
            .and_then(|value| value.strip_suffix(".log"))
        else {
            continue;
        };
        let parts: Vec<_> = identifier.split('-').collect();
        if parts.len() != 3
            || parts
                .iter()
                .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
        {
            continue;
        }
        if entry.path() != current && entry.file_type()?.is_file() {
            previous.push((entry.metadata()?.modified()?, entry.path()));
        }
    }
    previous.sort_by(|first, second| second.cmp(first));
    for (_, path) in previous.into_iter().skip(2) {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

fn same_path(first: &Path, second: &Path) -> bool {
    fn normalized(path: &Path) -> String {
        path.canonicalize()
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join(path))
            .to_string_lossy()
            .to_ascii_lowercase()
    }
    normalized(first) == normalized(second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_buffer_retains_full_session_and_keeps_problem_counts() {
        let mut logs = LogStore::new();
        for index in 0..3_000 {
            logs.push(&format!("frame={index} speed=1"));
        }
        assert_eq!(logs.lines().len(), 3_000);
        assert_eq!(logs.lines()[0].raw, "frame=0 speed=1");
        assert_eq!(logs.lines()[2_999].raw, "frame=2999 speed=1");
        assert_eq!(logs.problem_count, 0);
        logs.push_status("[ERR] decoder failed", false);
        assert_eq!(logs.problem_count, 1);
        assert!(
            logs.render(Lang::En, false, true)
                .contains("decoder failed")
        );
    }

    #[test]
    fn detail_view_and_activity_never_leak_raw_json_or_buffer_progress_spam() {
        let mut logs = LogStore::new();
        logs.push("[MLP] 开始编码");
        logs.push(r#"{"Kind":"PcmProgress","Name":"song.flac","Value":42}"#);
        logs.push(r#"{"Kind":"Finalized","Track":0,"Name":"song.flac","Value":null}"#);
        logs.push(r#"[author] {"Kind":"Finalized","Track":0}"#);
        logs.push(r#"{"Kind":"Detail","Name":"song.flac","Value":"{\"Kind\":\"Finalized\"}"}"#);
        logs.push(r#"[TASK] {"Action":"disc_plan""#);
        logs.push("out_time_us=5000000");
        logs.push("WARN: Button y coordinates are odd for button 1");
        logs.push("[space] C:\\: MLP 编码输出, required 1073741824 B, available 2147483648 B");

        assert_eq!(
            logs.activity_text(Lang::Zh),
            "正在准备音频：song.flac（42%）"
        );
        logs.push("[menu] Authoring 31 menu page(s)");
        assert_eq!(
            logs.activity_text(Lang::Zh),
            dvda_core::log_view::render_line(Lang::Zh.code(), "[menu] Authoring 31 menu page(s)")
        );
        let task_line = r#"[TASK] {"Action":"pcm_ok","Current":2,"Total":5,"Name":"Track A","Detail":"/proc/self/fd/357","Warning":false}"#;
        logs.push(task_line);
        assert_eq!(
            logs.activity_text(Lang::Zh),
            dvda_core::log_view::render_line(Lang::Zh.code(), task_line)
        );
        assert_eq!(logs.problem_count, 0);
        assert_eq!(
            localized_detail(Lang::Zh, r#"{"Kind":"Finalized","Track":0}"#),
            ""
        );

        let detail = logs.render(Lang::Zh, true, false).to_owned();
        assert!(detail.contains("[MLP] 开始编码"), "{detail}");
        assert!(detail.contains("空间检查 · C:\\"), "{detail}");
        for leaked in [
            "Finalized",
            "PcmProgress",
            "out_time_us",
            "odd for button",
            "\"Action\"",
            "{",
        ] {
            assert!(!detail.contains(leaked), "leaked {leaked} in: {detail}");
        }

        let summary = logs.render(Lang::Zh, false, false).to_owned();
        assert!(summary.contains("空间检查 · C:\\"), "{summary}");
        assert!(!summary.contains('{'), "{summary}");
    }

    #[test]
    fn detail_and_summary_views_keep_distinct_content() {
        let mut logs = LogStore::new();
        logs.push("frame=1 speed=1");
        logs.push_status(tr(Lang::Zh, "ready"), false);
        assert!(logs.render(Lang::En, true, false).contains("frame=1"));
        assert!(!logs.render(Lang::En, false, false).contains("frame=1"));
        assert!(logs.render(Lang::En, false, false).contains("Ready"));
    }

    #[test]
    fn render_revision_is_stable_when_hidden_detail_lines_arrive() {
        let mut logs = LogStore::new();
        logs.push_status(tr(Lang::Zh, "ready"), false);
        let (first_text, first_rev) = logs.render_with_revision(Lang::En, false, false);
        assert!(first_text.contains("Ready"));

        // Non-summary FFmpeg chatter must not bump the summary view revision.
        logs.push("frame=12 speed=2.0x");
        let (_, second_rev) = logs.render_with_revision(Lang::En, false, false);
        assert_eq!(second_rev, first_rev);

        // Switching to detail view or adding a summary line must bump revision.
        let (detail_text, detail_rev) = logs.render_with_revision(Lang::En, true, false);
        assert!(detail_text.contains("frame=12"));
        assert_ne!(detail_rev, first_rev);

        logs.clear();
        let (cleared_text, cleared_rev) = logs.render_with_revision(Lang::En, true, false);
        assert_eq!(cleared_text, "");
        assert_ne!(cleared_rev, detail_rev);
    }
}
