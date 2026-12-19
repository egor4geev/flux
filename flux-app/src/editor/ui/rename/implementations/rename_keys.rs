//! The field's keys, and opening it.

use flux_lsp::{lsp_types, position};
use gpui::{App, Context, KeyBinding, Window, actions};

use crate::editor::navigation::{Request, word_at};
use crate::editor::ui::rename::{RenameField, anchor_for};
use crate::i18n::tr;
use crate::workspace::Workspace;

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

/// Opens the rename field for the symbol at the cursor. `range` and `placeholder` come from
/// `prepareRename` when the server supports it; otherwise the word under the cursor is renamed.
pub(crate) fn open(
    workspace: &mut Workspace,
    request: Request,
    range: Option<lsp_types::Range>,
    placeholder: Option<String>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let found = {
        let editor = request.editor.read(cx);
        let text = editor.document.text();
        let range = match range {
            Some(range) => Some(position::range_from_lsp(text, range)),
            None => word_at(text, request.cursor),
        };
        range.map(|range| {
            let name = placeholder
                .clone()
                .unwrap_or_else(|| text.slice(range.clone()).to_string());
            // Under the symbol, if it is on screen; otherwise at the top, like other popovers.
            let anchor = editor
                .layout
                .as_ref()
                .and_then(|layout| layout.bounds_for_position(text, range.start))
                .map(anchor_for);
            (name, anchor)
        })
    };
    let Some((name, anchor)) = found else {
        return workspace.show_message(tr("Place the cursor on a symbol to rename it").into(), cx);
    };
    let weak = cx.entity().downgrade();
    workspace.toggle_modal(window, cx, move |window, cx| {
        RenameField::new(request, name, weak, window, cx)
    });
    if let Some(anchor) = anchor {
        workspace.anchor_modal(anchor);
    }
}
