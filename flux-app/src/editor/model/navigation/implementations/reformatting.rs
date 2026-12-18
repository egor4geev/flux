//! Reformatting a document with its server.

use std::ops::Range;

use flux_core::Rope;
use flux_core::text::line_start;
use flux_lsp::lsp_types::request::{Formatting, RangeFormatting};
use flux_lsp::lsp_types::{
    DocumentFormattingParams, DocumentRangeFormattingParams, FormattingOptions, OneOf, TextEdit,
};
use flux_lsp::position;
use futures::future::Either;
use gpui::{Context, Window};

use crate::base::theme;
use crate::editor::Editor;
use crate::editor::model::navigation::{ReformatCode, Request, report};
use crate::i18n::tr;
use crate::workspace::Workspace;

// --- Reformat ---

pub(in crate::editor::model::navigation) fn reformat(
    workspace: &mut Workspace,
    _: &ReformatCode,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(mut request) = Request::active(workspace, cx) else {
        return;
    };
    // Formatting may be another server's job (Python: ruff next to pyright).
    if let Some((server, uri)) =
        crate::editor::lsp::document_server_with(request.editor.read(cx), |caps| {
            supported(&caps.document_formatting_provider)
                || supported(&caps.document_range_formatting_provider)
        })
    {
        request.server = server;
        request.uri = uri;
    }
    let options = FormattingOptions {
        tab_size: theme::TAB_WIDTH as u32,
        insert_spaces: true,
        ..Default::default()
    };
    let (selection, version) = {
        let editor = request.editor.read(cx);
        let primary = editor.document.selection().primary();
        let selection = (!primary.is_empty())
            .then(|| position::range_to_lsp(editor.document.text(), primary.from()..primary.to()));
        (selection, crate::editor::lsp::document_version(editor))
    };
    let can_format_range = request
        .server
        .capabilities()
        .is_some_and(|capabilities| supported(&capabilities.document_range_formatting_provider));
    // With a selection, only the selection is formatted, if the server can do that.
    let response = match selection {
        Some(range) if can_format_range => Either::Left(request.server.request::<RangeFormatting>(
            DocumentRangeFormattingParams {
                text_document: request.document(),
                range,
                options,
                work_done_progress_params: Default::default(),
            },
        )),
        _ => Either::Right(
            request
                .server
                .request::<Formatting>(DocumentFormattingParams {
                    text_document: request.document(),
                    options,
                    work_done_progress_params: Default::default(),
                }),
        ),
    };
    let task = cx.spawn_in(window, async move |this, cx| {
        let result = response.await;
        this.update(cx, |this, cx| match result {
            Ok(edits) => request.editor.update(cx, |editor, cx| {
                // The edits are for the text the request was made for.
                if crate::editor::lsp::document_version(editor) != version {
                    let message = tr("The file changed while reformatting — try again");
                    return editor.show_status(message.into(), cx);
                }
                let message = if apply_formatting(editor, &edits.unwrap_or_default(), cx) {
                    tr("Reformatted")
                } else {
                    tr("Already formatted")
                };
                editor.show_status(message.into(), cx);
            }),
            Err(error) => report(this, "Reformat failed: {0}", &error, &request.server, cx),
        })
        .ok();
    });
    workspace.navigation.pending = Some(task);
}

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
fn supported<T>(capability: &Option<OneOf<bool, T>>) -> bool {
    matches!(capability, Some(OneOf::Left(true) | OneOf::Right(_)))
}

/// Applies formatting edits as one undo step; `false` if nothing changes. The cursor follows its
/// text; if the server replaced the whole document, it keeps its line and column.
fn apply_formatting(editor: &mut Editor, edits: &[TextEdit], cx: &mut Context<Editor>) -> bool {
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
