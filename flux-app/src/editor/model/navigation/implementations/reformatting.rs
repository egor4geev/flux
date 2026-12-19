//! Reformatting a document with its server.

use std::ops::Range;

use flux_core::Rope;
use flux_core::text::line_start;
use flux_lsp::lsp_types::{OneOf, TextEdit};
use gpui::Context;

use crate::editor::Editor;

/// Server edits of a document as ours: character ranges, and new text with the document's line
/// endings.
pub(crate) fn server_edits(
    text: &Rope,
    edits: &[TextEdit],
    line_ending: &str,
) -> Vec<(Range<usize>, String)> {
    flux_lsp::edit::from_lsp(text, edits)
        .into_iter()
        .map(|(range, new)| (range, with_line_ending(&new, line_ending)))
        .collect()
}

/// Servers send `\n` (some `\r\n`) whatever the file uses: a CRLF document gets `\r\n`.
pub(crate) fn with_line_ending(text: &str, line_ending: &str) -> String {
    let text = text.replace("\r\n", "\n");
    match line_ending {
        "\n" => text,
        ending => text.replace('\n', ending),
    }
}

/// A capability given as `true` or as options.
pub(in crate::editor) fn supported<T>(capability: &Option<OneOf<bool, T>>) -> bool {
    matches!(capability, Some(OneOf::Left(true) | OneOf::Right(_)))
}

/// Applies formatting edits as one undo step; `false` if nothing changes. The cursor follows its
/// text; if the server replaced the whole document, it keeps its line and column.
pub(in crate::editor) fn apply_formatting(
    editor: &mut Editor,
    edits: &[TextEdit],
    cx: &mut Context<Editor>,
) -> bool {
    let text = editor.document.text();
    let mut changes = server_edits(text, edits, editor.document.line_ending());
    // Some servers send edits that change nothing: they must not mark the file modified.
    changes.retain(|(range, new)| text.slice(range.clone()) != new.as_str());
    if changes.is_empty() {
        return false;
    }
    let whole = changes.len() == 1 && changes[0].0 == (0..text.len_chars());
    let head = editor.document.selection().primary().head;
    let line = text.char_to_line(head);
    let column = head - line_start(text, line);
    editor.replace_ranges(changes, cx);
    if whole {
        let position = editor.position(line, column);
        editor.select_range(position..position, cx);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_text_gets_the_document_line_endings() {
        assert_eq!(with_line_ending("a\nb\n", "\r\n"), "a\r\nb\r\n");
        assert_eq!(with_line_ending("a\r\nb", "\r\n"), "a\r\nb");
        assert_eq!(with_line_ending("a\r\nb\n", "\n"), "a\nb\n");
        assert_eq!(with_line_ending("name", "\r\n"), "name");
    }

    #[test]
    fn capabilities_given_as_options_count() {
        assert!(supported::<()>(&Some(OneOf::Left(true))));
        assert!(supported(&Some(OneOf::<bool, ()>::Right(()))));
        assert!(!supported::<()>(&Some(OneOf::Left(false))));
        assert!(!supported::<()>(&None));
    }
}
