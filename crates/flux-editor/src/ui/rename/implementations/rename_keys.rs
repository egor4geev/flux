//! The field's keys and target symbol resolution.

use flux_lsp::{lsp_types, position};
use gpui::{App, KeyBinding, actions};

use crate::navigation::{Request, word_at};
use crate::ui::popup;
use flux_base::popup::Anchor;

actions!(rename, [Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, Some("RenameField")),
            KeyBinding::new("escape", Dismiss, Some("RenameField")),
        ],
    );
}

/// The name of the symbol at the cursor, if there is one, and where it is on screen: the form goes
/// by it.
pub fn prepare_target(
    request: &Request,
    range: Option<lsp_types::Range>,
    placeholder: Option<String>,
    cx: &App,
) -> Option<(String, Option<Anchor>)> {
    let editor = request.editor.read(cx);
    let text = editor.document.text();
    let range = match range {
        Some(range) => Some(position::range_from_lsp(text, range)),
        None => word_at(text, request.cursor),
    }?;
    let name = placeholder.unwrap_or_else(|| text.slice(range.clone()).to_string());
    let anchor = popup::anchor(editor, range.start);
    Some((name, anchor))
}
