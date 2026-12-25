//! Problems made of an editor's diagnostics and of what a server published.

use flux_lsp::lsp_types;

use crate::Editor;
use crate::model::diagnostics::{Diagnostic, Problem, Severity, code_from_lsp, severity_from_lsp};

impl Problem {
    /// A diagnostic of `editor`'s document.
    pub fn of(diagnostic: &Diagnostic, editor: &Editor) -> Problem {
        let text = editor.document.text();
        let start = diagnostic.range.start.min(text.len_chars());
        let line = text.char_to_line(start);
        Problem {
            line: line + 1,
            column: start - text.line_to_char(line) + 1,
            severity: diagnostic.severity,
            message: diagnostic.message.trim().to_string(),
            origin: origin(diagnostic.source.as_deref(), diagnostic.code.as_deref()),
        }
    }

    /// A diagnostic a server published for a file no editor shows.
    pub fn published(diagnostic: &lsp_types::Diagnostic) -> Problem {
        Problem {
            line: diagnostic.range.start.line as usize + 1,
            column: diagnostic.range.start.character as usize + 1,
            severity: severity_from_lsp(diagnostic),
            message: diagnostic.message.trim().to_string(),
            origin: origin(
                diagnostic.source.as_deref(),
                code_from_lsp(diagnostic).as_deref(),
            ),
        }
    }
}

/// The problems of an open document: its servers' and the plugins', hints left out.
pub fn document_problems(editor: &Editor) -> Vec<Problem> {
    editor
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity != Severity::Hint)
        .map(|diagnostic| Problem::of(diagnostic, editor))
        .collect()
}

/// "rustc E0308".
fn origin(source: Option<&str>, code: Option<&str>) -> Option<String> {
    let origin = [source, code]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    (!origin.is_empty()).then_some(origin)
}
