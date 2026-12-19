use std::fmt::Write as _;
use std::path::Path;

use flux_core::Document;
use serde_json::Value;

use crate::agents::model::tools::{line_col, shown};

/// What [`open_request`] makes of a request: the line, the column, the selection's end (its line
/// and column) and the text of the reply.
pub(in crate::agents) type OpenRequest =
    (Option<usize>, usize, Option<(usize, Option<usize>)>, String);

/// Parses the selection and describes it on the calling thread before opening the tab.
pub(in crate::agents) fn open_request(
    input: &Value,
    path: &Path,
    root: Option<&Path>,
) -> OpenRequest {
    let number = |key: &str| input[key].as_u64().map(|n| (n as usize).max(1));
    let line = number("line");
    let column = number("column").unwrap_or(1);
    let end = number("end_line").map(|end_line| (end_line, number("end_column")));
    let shown_path = shown(path, root);
    let text = match (line, end) {
        (None, _) => format!("Opened {shown_path} in the editor."),
        (Some(line), None) => format!("Opened {shown_path} at line {line} in the editor."),
        (Some(line), Some((end_line, _))) => {
            format!("Opened {shown_path} in the editor, lines {line}–{end_line} selected.")
        }
    };
    (line, column, end, text)
}

/// Appends an open document's name and selection on the calling thread.
pub(in crate::agents) fn write_open_file(
    out: &mut String,
    document: &Document,
    is_active: bool,
    root: Option<&Path>,
) {
    let name = document
        .path()
        .map_or_else(|| document.display_name(), |path| shown(path, root));
    let text = document.text();
    let selection = document.selection().primary();
    let mut notes = Vec::new();
    if is_active {
        notes.push("active".to_string());
    }
    if document.is_modified() {
        notes.push("unsaved changes".to_string());
    }
    let (line, column) = line_col(text, selection.head);
    let mut place = format!("caret {line}:{column}");
    if selection.from() != selection.to() {
        let (from_line, from_column) = line_col(text, selection.from());
        let (to_line, to_column) = line_col(text, selection.to());
        let _ = write!(
            place,
            ", selection {from_line}:{from_column}–{to_line}:{to_column}"
        );
    }
    let notes = if notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", notes.join(", "))
    };
    let _ = writeln!(out, "- {name}{notes} — {place}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn open_selection_uses_one_based_defaults() {
        let input = json!({"line":0,"end_line":3});
        assert_eq!(
            open_request(&input, Path::new("lib.rs"), None),
            (
                Some(1),
                1,
                Some((3, None)),
                "Opened lib.rs in the editor, lines 1–3 selected.".into()
            )
        );
    }

    #[test]
    fn active_document_shows_the_caret() {
        let mut out = String::new();
        write_open_file(&mut out, &Document::from_text("abc"), true, None);
        assert_eq!(out, "- untitled (active) — caret 1:1\n");
    }
}
