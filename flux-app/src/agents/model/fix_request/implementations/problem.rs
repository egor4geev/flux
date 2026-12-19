//! A problem made of an editor's diagnostic.

use crate::agents::model::fix_request::Problem;
use crate::editor::Editor;
use crate::editor::diagnostics::Diagnostic;

impl Problem {
    /// A diagnostic of `editor`'s document.
    pub fn of(diagnostic: &Diagnostic, editor: &Editor) -> Problem {
        let text = editor.document.text();
        let start = diagnostic.range.start.min(text.len_chars());
        let line = text.char_to_line(start);
        let origin = [diagnostic.source.as_deref(), diagnostic.code.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        Problem {
            line: line + 1,
            column: start - text.line_to_char(line) + 1,
            severity: diagnostic.severity,
            message: diagnostic.message.trim().to_string(),
            origin: (!origin.is_empty()).then_some(origin),
        }
    }
}
