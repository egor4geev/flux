//! A problem as the model reads it.

use crate::model::tools::cut;
use flux_editor::diagnostics::{Problem, Severity};

/// "3:5 error: mismatched types [rustc E0308]".
pub(in crate::model::tools) fn problem_line(problem: &Problem) -> String {
    let severity = match problem.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
        Severity::Hint => "hint",
    };
    let message = problem.message.lines().collect::<Vec<_>>().join(" ");
    let line = format!(
        "{}:{} {severity}: {}",
        problem.line,
        problem.column,
        cut(&message, 400)
    );
    match &problem.origin {
        Some(origin) => format!("{line} [{origin}]"),
        None => line,
    }
}
