//! Shared severity classification and diagnostic presentation.
//!
//! Build and verification diagnostics can cross serialized boundaries. Accept
//! both numeric severities and their historical textual spellings in one place
//! so every host agrees on which entries fail a task or indicate a warning.

use crate::preparation::models::Issue;
use dvda_native::media::Callbacks;
use serde_json::Value;

/// Normalized severity: `2` for errors, `1` for warnings, `0` otherwise.
#[must_use]
pub fn severity(value: &Value) -> i64 {
    match value.get("Severity") {
        Some(Value::Number(number)) => match number.as_i64() {
            Some(1) => 1,
            Some(2) => 2,
            _ => 0,
        },
        Some(Value::String(text)) => {
            let text = text.trim();
            if ["2", "error", "fatal", "fail"]
                .iter()
                .any(|name| text.eq_ignore_ascii_case(name))
            {
                2
            } else {
                i64::from(
                    ["1", "warn", "warning"]
                        .iter()
                        .any(|name| text.eq_ignore_ascii_case(name)),
                )
            }
        }
        _ => 0,
    }
}

/// Whether a serialized diagnostic represents a task error.
#[must_use]
pub fn is_error(value: &Value) -> bool {
    severity(value) == 2
}

/// Emit normalized diagnostics through the ordinary task callback stream.
pub fn emit_diagnostics(callbacks: &mut dyn Callbacks, diagnostics: &[Value]) {
    for diagnostic in diagnostics {
        if let Some(message) = diagnostic.get("Message").and_then(Value::as_str) {
            let level = severity(diagnostic);
            let code = diagnostic.get("Code").and_then(Value::as_str).unwrap_or("");
            let prefix = match level {
                2 => "[错误]",
                1 => "[警告]",
                _ => "[信息]",
            };
            let mut text = format!("{prefix} {message}");
            if !code.trim().is_empty() {
                text.push_str(" [");
                text.push_str(code);
                text.push(']');
            }
            callbacks.emit(if level == 2 { 2 } else { 1 }, &text);
        }
    }
}

/// Emit preparation issues with their full indented context.
pub fn emit_preparation_issues(callbacks: &mut dyn Callbacks, issues: &[Issue]) {
    for issue in issues {
        let mut text = format!("[{}] {}", issue.level, issue.title);
        for part in [&issue.reason, &issue.path]
            .into_iter()
            .chain(&issue.detail)
        {
            for line in part.lines().filter(|line| !line.is_empty()) {
                text.push_str("\n    ");
                text.push_str(line);
            }
        }
        callbacks.emit(if issue.level == "FAIL" { 2 } else { 1 }, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Collect(Vec<(i32, String)>);

    impl Callbacks for Collect {
        fn emit(&mut self, stream: i32, text: &str) {
            self.0.push((stream, text.to_owned()));
        }

        fn cancelled(&mut self) -> bool {
            false
        }
    }

    #[test]
    fn severity_accepts_numeric_and_textual_spellings() {
        for (value, expected) in [
            (json!({"Severity": 2}), 2),
            (json!({"Severity": 1}), 1),
            (json!({"Severity": 0}), 0),
            (json!({"Severity": " Error "}), 2),
            (json!({"Severity": "fatal"}), 2),
            (json!({"Severity": "Fail"}), 2),
            (json!({"Severity": "2"}), 2),
            (json!({"Severity": "warning"}), 1),
            (json!({"Severity": "WARN"}), 1),
            (json!({"Severity": "1"}), 1),
            (json!({"Severity": "info"}), 0),
            (json!({"Severity": null}), 0),
            (json!({}), 0),
        ] {
            assert_eq!(severity(&value), expected, "{value}");
        }
        assert!(is_error(&json!({"Severity": "Error"})));
        assert!(is_error(&json!({"Severity": 2})));
        assert!(!is_error(&json!({"Severity": "Warning"})));
        assert!(!is_error(&json!({"Severity": 3})));
    }

    #[test]
    fn emit_diagnostics_handles_numeric_and_string_severities() {
        let mut collect = Collect(Vec::new());
        emit_diagnostics(
            &mut collect,
            &[
                json!({"Severity": 2, "Code": "E1", "Message": "err"}),
                json!({"Severity": "Warning", "Code": "W1", "Message": "warn"}),
                json!({"Severity": "Error", "Code": "E2", "Message": "err2"}),
                json!({"Severity": 0, "Code": "", "Message": "info"}),
            ],
        );
        assert_eq!(
            collect.0,
            vec![
                (2, "[错误] err [E1]".into()),
                (1, "[警告] warn [W1]".into()),
                (2, "[错误] err2 [E2]".into()),
                (1, "[信息] info".into()),
            ]
        );
    }

    #[test]
    fn emit_preparation_issues_keeps_indented_evidence_in_order() {
        let mut collect = Collect(Vec::new());
        emit_preparation_issues(
            &mut collect,
            &[
                Issue {
                    level: "FAIL".into(),
                    title: "Missing track".into(),
                    reason: "decoder failed\nsecond line".into(),
                    path: "D:/album/song.flac".into(),
                    detail: vec!["expected 24 bit".into(), String::new()],
                },
                Issue {
                    level: "WARN".into(),
                    title: "Metadata missing".into(),
                    reason: "no album tag".into(),
                    path: String::new(),
                    detail: Vec::new(),
                },
            ],
        );
        assert_eq!(
            collect.0,
            vec![
                (
                    2,
                    "[FAIL] Missing track\n    decoder failed\n    second line\n    D:/album/song.flac\n    expected 24 bit".into(),
                ),
                (1, "[WARN] Metadata missing\n    no album tag".into()),
            ]
        );
    }
}
