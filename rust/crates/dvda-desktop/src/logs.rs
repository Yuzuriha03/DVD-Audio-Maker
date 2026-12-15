use std::{
    cell::OnceCell,
    env,
    fmt::Write as _,
    fs,
    io::{BufWriter, Read as _, Write as _},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::{
    i18n::{Lang, tr},
    native,
};
use dvda_core::localization;
use slint::{Model, SharedString, VecModel};

#[derive(Clone, Debug, PartialEq, Eq)]
enum LogMessage {
    Text(String),
    Export { path: PathBuf, incomplete: bool },
}

impl LogMessage {
    fn plain(&self, lang: Lang) -> std::borrow::Cow<'_, str> {
        match self {
            Self::Text(text) => text.as_str().into(),
            Self::Export { path, incomplete } => {
                let key = if *incomplete {
                    "log_exported_partial"
                } else {
                    "log_exported"
                };
                format!("{}: {}", tr(lang, key), path.display()).into()
            }
        }
    }
}

struct LogLine {
    message: LogMessage,
    problem: bool,
    timestamp: String,
    force_summary: bool,
}

pub(crate) enum LogExport {
    File(fs::File, u64),
    Memory(String),
}

impl LogExport {
    pub(crate) const fn is_incomplete(&self) -> bool {
        matches!(self, Self::Memory(_))
    }

    pub(crate) fn write(self, destination: &Path) -> std::io::Result<()> {
        match self {
            Self::File(source, length) => {
                let mut output = fs::File::create(destination)?;
                let copied = std::io::copy(&mut source.take(length), &mut output)?;
                if copied != length {
                    return Err(std::io::ErrorKind::UnexpectedEof.into());
                }
                output.flush()
            }
            Self::Memory(text) => fs::write(destination, text),
        }
    }
}

#[derive(Default)]
struct LogFile {
    file: Option<(BufWriter<fs::File>, PathBuf)>,
    error: Option<String>,
    failed: bool,
}

impl LogFile {
    fn fail(&mut self, error: &std::io::Error) {
        self.error = Some(match &self.file {
            Some((_, path)) => format!("{}: {error}", path.display()),
            None => error.to_string(),
        });
        self.failed = true;
        self.file = None;
    }

    fn flush(&mut self) {
        if let Some((file, _)) = &mut self.file
            && let Err(error) = file.flush()
        {
            self.fail(&error);
        }
    }

    fn write(&mut self, timestamp: &str, text: &str, problem: bool) {
        let Some((file, _)) = &mut self.file else {
            return;
        };
        for line in text.split(['\r', '\n']).filter(|line| !line.is_empty()) {
            if let Err(error) = writeln!(file, "[{timestamp}] {line}") {
                self.fail(&error);
                return;
            }
        }
        if problem {
            self.flush();
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct LogWriter(Arc<Mutex<LogFile>>);

impl LogWriter {
    fn lock(&self) -> MutexGuard<'_, LogFile> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn lock_and_flush(&self) {
        self.lock().flush();
    }

    pub(crate) fn collect(&self, messages: impl Iterator<Item = String>) -> LogBatch {
        let mut batch = LogBatch::default();
        for text in messages {
            batch.append(self, &text, false, false);
        }
        batch
    }
}

#[derive(Default)]
pub(crate) struct LogBatch {
    lines: Vec<LogLine>,
    problems: usize,
    activity: Option<LogMessage>,
}

impl LogBatch {
    fn append(&mut self, writer: &LogWriter, text: &str, problem: bool, force_summary: bool) {
        let (hour, minute, second) = native::local_time();
        let timestamp = format!("{hour:02}:{minute:02}:{second:02}");
        let count = dvda_core::log_view::classify_message(text, problem, force_summary, |line| {
            if line.update_activity {
                self.activity = Some(LogMessage::Text(line.raw.to_owned()));
            }
            if line.retain {
                self.lines.push(LogLine {
                    message: LogMessage::Text(line.raw.to_owned()),
                    problem: line.problem,
                    timestamp: timestamp.clone(),
                    force_summary: line.force_summary,
                });
            }
        });
        self.problems += count;
        writer.lock().write(&timestamp, text, count != 0);
    }
}

struct RenderedLine {
    text: String,
    folded: OnceCell<String>,
    problem: bool,
}

impl RenderedLine {
    fn matches(&self, query: &str, problems_only: bool) -> bool {
        let folded = if query.is_empty() || (problems_only && !self.problem) {
            ""
        } else {
            self.folded.get_or_init(|| self.text.to_lowercase())
        };
        dvda_core::log_view::search_matches_folded(self.problem, folded, query, problems_only)
    }
}

struct RenderedCache {
    lang: Lang,
    detail: bool,
    processed: usize,
    rows: Vec<RenderedLine>,
    problems_only: bool,
    query: String,
    matches: Vec<usize>,
}

impl RenderedCache {
    // Keep selection across neighbouring lines and limit each visible text
    // layout to a small block. Only the open block changes on append.
    fn sync_blocks(&self, blocks: &VecModel<SharedString>, previous: usize) {
        const BLOCK_LINES: usize = 32;
        let start = previous / BLOCK_LINES;
        let mut changed = self.matches[start * BLOCK_LINES..]
            .chunks(BLOCK_LINES)
            .map(|indices| {
                let mut block = String::new();
                for &index in indices {
                    if !block.is_empty() {
                        block.push('\n');
                    }
                    block.push_str(&self.rows[index].text);
                }
                SharedString::from(block.as_str())
            });
        if previous == 0 {
            blocks.set_vec(changed.collect::<Vec<_>>());
        } else {
            if start < blocks.row_count()
                && let Some(block) = changed.next()
            {
                blocks.set_row_data(start, block);
            }
            blocks.extend(changed);
        }
    }

    fn update(&mut self, lines: &[LogLine], problems_only: bool, query: String) -> bool {
        let old_count = self.matches.len();
        let previous = self.rows.len();
        let changed = self.query != query || self.problems_only != problems_only;

        // When the search is narrowed, only earlier matches need another look.
        if changed {
            if query.starts_with(&self.query) && (!self.problems_only || problems_only) {
                self.matches
                    .retain(|&i| self.rows[i].matches(&query, problems_only));
            } else {
                self.matches.clear();
                self.matches
                    .extend((0..previous).filter(|&i| self.rows[i].matches(&query, problems_only)));
            }
            self.query = query;
            self.problems_only = problems_only;
        }
        for line in &lines[self.processed..] {
            let text = match &line.message {
                LogMessage::Text(raw) if self.detail => localized_detail(self.lang, raw),
                LogMessage::Text(raw) => summary(self.lang, raw, line.force_summary),
                LogMessage::Export { .. } => line.message.plain(self.lang).into_owned(),
            };
            if text.is_empty() {
                continue;
            }
            let row = RenderedLine {
                text: format!("{}  {text}", line.timestamp),
                folded: OnceCell::new(),
                problem: line.problem,
            };
            if row.matches(&self.query, problems_only) {
                self.matches.push(self.rows.len());
            }
            self.rows.push(row);
        }
        self.processed = lines.len();
        changed || self.matches.len() != old_count
    }
}

#[derive(Default)]
pub(crate) struct LogStore {
    lines: Vec<LogLine>,
    pub writer: LogWriter,
    pub problem_count: usize,
    activity: Option<LogMessage>,
    render_revision: u64,
    render_cache: Option<RenderedCache>,
    pub blocks: Rc<VecModel<SharedString>>,
}

impl LogStore {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn ensure_file(&mut self) -> Result<(), String> {
        let mut output = self.writer.lock();
        if output.file.is_some() {
            return Ok(());
        }
        let (file, path) = open_session_log().map_err(|error| {
            output.failed = true;
            error.to_string()
        })?;
        output.file = Some((BufWriter::with_capacity(16 * 1024, file), path));
        output.failed = false;
        Ok(())
    }

    pub(crate) fn flush(&self) {
        self.writer.lock().flush();
    }

    pub(crate) fn take_file_error(&self) -> Option<String> {
        self.writer
            .lock()
            .error
            .take()
            .map(|detail| format!("无法继续保存完整日志。请检查磁盘空间或目录权限。{detail}"))
    }

    pub(crate) fn clear(&mut self) {
        self.flush();
        self.writer = LogWriter::default();
        self.clear_view();
    }

    pub(crate) fn clear_view(&mut self) {
        self.lines.clear();
        self.problem_count = 0;
        self.activity = None;
        self.render_revision = self.render_revision.wrapping_add(1);
        self.render_cache = None;
        self.blocks.set_vec(Vec::new());
    }

    pub(crate) fn extend(&mut self, batch: LogBatch) {
        self.lines.extend(batch.lines);
        self.problem_count += batch.problems;
        if batch.activity.is_some() {
            self.activity = batch.activity;
        }
    }

    #[cfg(test)]
    pub(crate) fn push(&mut self, text: &str) {
        self.extend(self.writer.collect(std::iter::once(text.to_owned())));
    }

    pub(crate) fn push_status(&mut self, text: &str, problem: bool) {
        let mut batch = LogBatch::default();
        batch.append(&self.writer, text, problem, true);
        self.extend(batch);
    }

    pub(crate) fn push_export(&mut self, path: PathBuf, incomplete: bool, lang: Lang) -> String {
        let message = LogMessage::Export { path, incomplete };
        let text = message.plain(lang).into_owned();
        let (hour, minute, second) = native::local_time();
        let timestamp = format!("{hour:02}:{minute:02}:{second:02}");
        self.writer.lock().write(&timestamp, &text, incomplete);
        self.problem_count += usize::from(incomplete);
        self.activity = Some(message.clone());
        self.lines.push(LogLine {
            message,
            problem: incomplete,
            timestamp,
            force_summary: true,
        });
        text
    }

    pub(crate) fn update_view(
        &mut self,
        lang: Lang,
        detail: bool,
        problems_only: bool,
        query: &str,
    ) -> u64 {
        let rebuild = self
            .render_cache
            .as_ref()
            .is_none_or(|cache| cache.lang != lang || cache.detail != detail);
        if rebuild {
            self.render_cache = Some(RenderedCache {
                lang,
                detail,
                problems_only,
                query: String::new(),
                processed: 0,
                rows: Vec::new(),
                matches: Vec::new(),
            });
            self.render_revision = self.render_revision.wrapping_add(1);
        }
        let cache = self.render_cache.as_mut().unwrap();
        let query = dvda_core::log_view::normalize_search_query(query);
        let reset = rebuild || cache.query != query || cache.problems_only != problems_only;
        let previous = cache.matches.len();
        if cache.update(&self.lines, problems_only, query) || rebuild {
            self.render_revision = self.render_revision.wrapping_add(1);
            cache.sync_blocks(&self.blocks, if reset { 0 } else { previous });
        }
        self.render_revision
    }

    pub(crate) fn full_text(&self) -> String {
        let Some(cache) = &self.render_cache else {
            return String::new();
        };
        let mut output = String::new();
        for &index in &cache.matches {
            output.push_str(&cache.rows[index].text);
            output.push('\n');
        }
        output
    }

    #[cfg(test)]
    fn render(&mut self, lang: Lang, detail: bool, problems_only: bool) -> String {
        self.render_with_revision(lang, detail, problems_only).0
    }

    #[cfg(test)]
    fn render_with_revision(
        &mut self,
        lang: Lang,
        detail: bool,
        problems_only: bool,
    ) -> (String, u64) {
        self.render_filtered(lang, detail, problems_only, "")
    }

    #[cfg(test)]
    fn render_filtered(
        &mut self,
        lang: Lang,
        detail: bool,
        problems_only: bool,
        query: &str,
    ) -> (String, u64) {
        let revision = self.update_view(lang, detail, problems_only, query);
        (self.full_text(), revision)
    }

    pub(crate) fn view_notice(&self, lang: Lang) -> String {
        if self.writer.lock().failed {
            return localization::translate(
                lang.code(),
                "无法继续保存完整日志。请检查磁盘空间或目录权限。",
            );
        }
        String::new()
    }

    pub(crate) fn activity_text(&self, lang: Lang) -> String {
        match &self.activity {
            None => String::new(),
            Some(LogMessage::Text(raw)) => summary(lang, raw, true),
            Some(message @ LogMessage::Export { .. }) => message.plain(lang).into_owned(),
        }
    }

    pub(crate) fn snapshot(&mut self, destination: &Path, lang: Lang) -> Result<LogExport, String> {
        let mut disk = self.writer.lock();
        if let Some((file, source)) = &mut disk.file {
            if same_path(source, destination) {
                return Err(tr(lang, "active_log").into());
            }
            if let Err(error) = file.flush() {
                disk.fail(&error);
                return Err(error.to_string());
            }
            let source = fs::File::open(source).map_err(|e| e.to_string())?;
            let length = source.metadata().map_err(|e| e.to_string())?.len();
            return Ok(LogExport::File(source, length));
        }
        drop(disk);
        let mut output = String::new();
        for line in &self.lines {
            let _ = write!(
                output,
                "[{}] {}\r\n",
                line.timestamp,
                line.message.plain(lang)
            );
        }
        Ok(LogExport::Memory(output))
    }
}

fn summary(lang: Lang, raw: &str, force_summary: bool) -> String {
    let rendered = dvda_core::log_view::render_line(lang.code(), raw);
    if !rendered.is_empty() && rendered != raw {
        return rendered;
    }
    if force_summary {
        let detail = localized_detail(lang, raw);
        if !detail.is_empty() {
            return detail;
        }
    }
    rendered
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
        return if event.detail.is_empty() || message.contains(&event.detail) {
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
    if let Some((level, message)) =
        dvda_core::log_view::translate_prefixed_diagnostic(lang.code(), text)
    {
        let label = match level {
            dvda_core::log_view::DiagnosticLevel::Error => tr(lang, "log_error_prefix"),
            dvda_core::log_view::DiagnosticLevel::Warning => tr(lang, "log_warning_prefix"),
            dvda_core::log_view::DiagnosticLevel::Info => dvda_core::log_view::phrase(
                dvda_core::log_view::Lang::from_code(lang.code()),
                "信息：",
                "資訊：",
                "Info: ",
                "情報：",
                "정보: ",
            ),
        };
        return if message.is_empty() {
            label.trim_end().to_owned()
        } else {
            format!("{label}{message}")
        };
    }
    for key in [
        "ready",
        "ready_hint",
        "loaded",
        "done",
        "failed",
        "cancelled",
        "cancelled_detail",
        "stopping",
        "started_build",
        "progress_deleted",
        "worker_failed",
        "advice_permission",
        "advice_timeout",
        "advice_general",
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
    let primary = env::current_exe()?
        .parent()
        .ok_or_else(|| std::io::Error::other("Missing application directory"))?
        .to_owned();
    match open_session_log_in(&primary) {
        Ok(opened) => Ok(opened),
        Err(primary_error) => {
            let Some(local_profile) = dvda_core::app::local_profile_path() else {
                return Err(primary_error);
            };
            let fallback = local_profile.with_file_name("logs");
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
        let view = logs.render(Lang::En, true, false);
        assert_eq!(view.lines().count(), 3_000);
        assert!(view.contains("frame=0 speed=1"));
        assert!(view.contains("frame=1500 speed=1"));
        assert!(view.contains("frame=2999 speed=1"));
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

        let detail = logs.render(Lang::Zh, true, false);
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

        let summary = logs.render(Lang::Zh, false, false);
        assert!(summary.contains("空间检查 · C:\\"), "{summary}");
        assert!(!summary.contains('{'), "{summary}");
    }

    #[test]
    fn preparation_details_are_searchable_and_counted_once() {
        let mut logs = LogStore::new();
        logs.push("[FAIL] Missing track\r\n    decoder failed\n    D:/album/song.flac\n    expected 24 bit");
        logs.push_status("One error\nAnother error", true);
        assert_eq!(logs.problem_count, 2);
        let summary = logs.render(Lang::En, false, true);
        for detail in [
            "decoder failed",
            "D:/album/song.flac",
            "expected 24 bit",
            "Another error",
        ] {
            assert!(summary.contains(detail), "{summary}");
        }
        let filtered = logs.render_filtered(Lang::En, false, true, "SONG").0;
        assert!(filtered.contains("song.flac"));
        assert!(!filtered.contains("expected 24 bit"));
        assert_eq!(
            logs.render_filtered(Lang::En, false, true, "no such term")
                .0,
            ""
        );
    }

    #[test]
    fn full_history_stays_viewable_searchable_and_copied_beyond_old_limits() {
        let mut logs = LogStore::new();
        logs.push("needle-first");
        for index in 0..10_000 {
            logs.push(&format!("frame={index} speed=1"));
        }
        logs.push("needle-middle");
        logs.push("needle-last");
        let detail = logs.render(Lang::En, true, false);
        assert!(detail.contains("needle-first"));
        assert!(detail.contains("frame=0 speed=1"));
        assert!(detail.contains("frame=5000 speed=1"));
        assert!(detail.contains("needle-middle"));
        assert!(detail.contains("needle-last"));
        assert_eq!(logs.problem_count, 0);

        for needle in ["NEEDLE-FIRST", "NEEDLE-MIDDLE", "frame=0", "NEEDLE-LAST"] {
            let filtered = logs.render_filtered(Lang::En, true, false, needle).0;
            assert!(!filtered.is_empty(), "missing {needle}");
        }
        let copied = logs.render(Lang::En, true, false);
        assert!(copied.contains("needle-first") && copied.contains("needle-last"));
        for expected in ["needle-first", "frame=5000 speed=1", "needle-last"] {
            assert!(
                logs.blocks
                    .iter()
                    .any(|block| block.as_str().contains(expected)),
                "missing {expected} in rendered blocks"
            );
        }
    }

    #[test]
    fn export_is_per_task_and_independent_of_later_entries() {
        let root = env::temp_dir().join(format!("dvda-log-test-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let mut logs = LogStore::new();
        let (old, old_path) = open_session_log_in(&root).unwrap();
        logs.writer.lock().file = Some((BufWriter::new(old), old_path));
        logs.push("previous job");
        logs.clear();
        assert!(logs.writer.lock().file.is_none());
        let (file, path) = open_session_log_in(&root).unwrap();
        logs.writer.lock().file = Some((BufWriter::new(file), path));
        logs.push("first line");
        logs.push("[FAIL] old issue");
        for index in 0..10_000 {
            logs.push(&format!("frame={index} speed=1"));
        }
        logs.push("last line");

        let view = logs.render(Lang::En, true, false);
        assert!(view.contains("first line"));
        assert!(view.contains("frame=0 speed=1"));
        assert!(view.contains("frame=5000 speed=1"));
        assert!(view.contains("last line"));
        assert!(logs.render(Lang::En, false, true).contains("old issue"));

        let out = root.join("export.txt");
        let snapshot = logs.snapshot(&out, Lang::En).unwrap();
        logs.push("after snapshot");
        snapshot.write(&out).unwrap();
        let text = fs::read_to_string(out).unwrap();
        assert!(text.contains("first line") && text.contains("last line"));
        assert!(text.contains("frame=5000 speed=1"));
        assert!(!text.contains("previous job") && !text.contains("after snapshot"));
        drop(logs);
        fs::remove_dir_all(root).unwrap();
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

    #[test]
    fn summary_and_activity_retranslate_status_when_the_language_changes() {
        let mut logs = LogStore::new();
        logs.push_status(tr(Lang::Zh, "failed"), true);
        assert!(logs.render(Lang::En, false, true).contains("Task failed."));
        assert_eq!(logs.activity_text(Lang::En), tr(Lang::En, "failed"));

        logs.clear_view();
        logs.push_status(tr(Lang::En, "progress_deleted"), false);
        assert_eq!(
            logs.activity_text(Lang::Zh),
            tr(Lang::Zh, "progress_deleted")
        );
        let summary = logs.render(Lang::Zh, false, false);
        assert!(summary.contains(tr(Lang::Zh, "progress_deleted")));
        assert!(!summary.contains("progress_deleted"));

        logs.clear_view();
        logs.push("[错误] 处理超时。请检查音源和工具状态；可导出详细日志排查。 [MLP_TIMEOUT]");
        let detail = logs.render(Lang::En, true, false);
        assert!(detail.contains("Error: "), "{detail}");
        assert!(detail.ends_with(" [MLP_TIMEOUT]\n"), "{detail}");
        assert!(!detail.contains("处理超时"), "{detail}");

        logs.clear_view();
        logs.push("[警告] 续跑记录无法读取，将重新出盘: corrupt JSON");
        let prefixed = logs.render(Lang::En, true, false);
        assert!(prefixed.contains("Warning: "), "{prefixed}");
        assert!(prefixed.contains("corrupt JSON"), "{prefixed}");
        assert!(!prefixed.contains("续跑记录无法读取"), "{prefixed}");

        logs.clear_view();
        logs.push_status(tr(Lang::Zh, "advice_timeout"), false);
        assert_eq!(logs.activity_text(Lang::En), tr(Lang::En, "advice_timeout"));
    }

    #[test]
    fn export_notices_keep_their_path_and_severity_across_languages() {
        let path = PathBuf::from(r"C:\error\日志 [copy].txt");
        for (incomplete, key) in [(false, "log_exported"), (true, "log_exported_partial")] {
            let mut logs = LogStore::new();
            let notice = logs.push_export(path.clone(), incomplete, Lang::Zh);
            assert_eq!(notice, format!("{}: {}", tr(Lang::Zh, key), path.display()));
            assert_eq!(logs.problem_count, usize::from(incomplete));
            for lang in [Lang::En, Lang::ZhHant, Lang::Ja, Lang::Ko, Lang::Zh] {
                let expected = format!("{}: {}", tr(lang, key), path.display());
                assert_eq!(logs.activity_text(lang), expected);
                assert!(logs.render(lang, true, false).contains(&expected));
                assert!(logs.render(lang, false, false).contains(&expected));
                assert_eq!(
                    logs.render(lang, false, true).contains(&expected),
                    incomplete
                );
            }
        }
    }

    #[test]
    fn runtime_file_failure_is_reported_once_and_full_history_stays_viewable() {
        let root = env::temp_dir().join(format!("dvda-log-failure-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let (_, path) = open_session_log_in(&root).unwrap();
        let mut logs = LogStore::new();
        logs.writer.lock().file = Some((BufWriter::new(fs::File::open(&path).unwrap()), path));
        logs.push("[FAIL] cannot reach disk");
        let error = logs.take_file_error().expect("runtime write failure");
        assert!(error.contains("gui-"), "{error}");
        assert!(logs.take_file_error().is_none());
        assert_ne!(logs.view_notice(Lang::En), "");
        logs.push_status(&error, true);
        assert_ne!(logs.activity_text(Lang::En), error);

        for index in 0..10_000 {
            logs.push(&format!("frame={index} speed=1"));
        }
        logs.push("last retained line");
        let view = logs.render(Lang::En, true, false);
        assert!(view.contains("cannot reach disk"));
        assert!(view.contains("frame=0 speed=1"));
        assert!(view.contains("frame=5000 speed=1"));
        assert!(view.contains("last retained line"));
        let failed_line = logs.render_filtered(Lang::En, true, false, "cannot reach disk");
        assert!(failed_line.0.contains("cannot reach disk"));
        let failure_detail = logs.render_filtered(Lang::En, true, false, "gui-");
        assert!(failure_detail.0.contains("gui-"));
        let snapshot = logs.snapshot(&root.join("snapshot.log"), Lang::En).unwrap();
        assert!(snapshot.is_incomplete());
        drop(logs);
        fs::remove_dir_all(root).unwrap();
    }
}
