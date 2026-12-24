//! The field's keys and target symbol resolution.

use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::{OneOf, RenameOptions};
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

/// What the form opens with: the word at the cursor and where it is on screen. A server that names
/// symbols itself is asked at a sign too (`--accent`, from its first dash): the form opens empty and
/// gets the name from the answer.
pub fn prepare_target(request: &Request, cx: &App) -> Option<(String, Option<Anchor>)> {
    let editor = request.editor.read(cx);
    let text = editor.document.text();
    let at_sign = || {
        let sign = text.get_char(request.cursor)?;
        (!sign.is_whitespace() && names_symbols(&request.server))
            .then_some(request.cursor..request.cursor)
    };
    let word = word_at(text, request.cursor).or_else(at_sign)?;
    let anchor = popup::anchor(editor, word.start);
    Some((text.slice(word).to_string(), anchor))
}

/// Whether the server says what the symbol at the cursor is called, or that it can't be renamed.
pub(in crate::ui::rename) fn names_symbols(server: &LanguageServer) -> bool {
    server.capabilities().is_some_and(|capabilities| {
        matches!(
            capabilities.rename_provider,
            Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
                ..
            }))
        )
    })
}
