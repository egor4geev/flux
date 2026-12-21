//! The field's keys and target symbol resolution.

use flux_lsp::{lsp_types, position};
use gpui::{App, KeyBinding, Pixels, Point, actions};

use crate::editor::navigation::{Request, word_at};
use crate::editor::ui::rename::anchor_for;

actions!(rename, [Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, Some("RenameField")),
            KeyBinding::new("escape", Dismiss, Some("RenameField")),
        ],
    );
}

/// Computes the initial symbol name and popover anchor under the symbol, if the cursor is on one.
pub fn prepare_target(
    request: &Request,
    range: Option<lsp_types::Range>,
    placeholder: Option<String>,
    cx: &App,
) -> Option<(String, Option<Point<Pixels>>)> {
    let editor = request.editor.read(cx);
    let text = editor.document.text();
    let range = match range {
        Some(range) => Some(position::range_from_lsp(text, range)),
        None => word_at(text, request.cursor),
    }?;
    let name = placeholder.unwrap_or_else(|| text.slice(range.clone()).to_string());
    // Under the symbol, if it is on screen; otherwise at the top, like other popovers.
    let anchor = editor
        .layout
        .as_ref()
        .and_then(|layout| layout.bounds_for_position(text, range.start))
        .map(anchor_for);
    Some((name, anchor))
}
