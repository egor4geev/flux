//! Asking a server: its errors, the symbol and the word at the cursor.

use std::ops::Range;

use flux_core::text::{CharClass, char_class};
use flux_core::{Rope, movement};
use flux_lsp::{LanguageServer, RequestError};
use gpui::Context;

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::Editor;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// The JSON-RPC error of a method the server doesn't have.
const METHOD_NOT_FOUND: i64 = -32601;

/// An error for the status bar: "Find usages failed: …". `None` when there is nothing to say: the
/// answer is outdated (the request was replaced by a newer one, or the text changed meanwhile).
pub(crate) fn error_message(
    template: &str,
    error: &RequestError,
    server: &LanguageServer,
) -> Option<String> {
    if error.is_outdated() {
        return None;
    }
    let reason = match error {
        RequestError::Server { code, .. } if *code == METHOD_NOT_FOUND => {
            trf("{0} doesn't support this", &[&server.name()])
        }
        RequestError::Server { message, .. } => message.clone(),
        RequestError::Exited => trf("{0} has stopped", &[&server.name()]),
        RequestError::Decode(detail) => trf("unexpected response: {0}", &[detail]),
        RequestError::NotReady => tr("the language server is starting").to_string(),
    };
    Some(trf(template, &[&reason]))
}

pub(in crate::editor::model::navigation) fn report(
    workspace: &mut Workspace,
    template: &str,
    error: &RequestError,
    server: &LanguageServer,
    cx: &mut Context<Workspace>,
) {
    let Some(message) = error_message(template, error, server) else {
        return;
    };
    // The server failed the request: an error of its own, kept in the journal. "Starting", "doesn't
    // support this" and "has stopped" (told when it stopped) are hints at the action.
    let failed = match error {
        RequestError::Server { code, .. } => *code != METHOD_NOT_FOUND,
        RequestError::Decode(_) => true,
        _ => false,
    };
    if failed {
        let notification = Notification::error(message)
            .body(server.name().to_string())
            .group(NotificationGroup::LanguageServers);
        workspace.notify(notification, cx);
    } else {
        workspace.show_message(message.into(), cx);
    }
}

/// The word under the cursor, for titles ("Filter usages of foo…").
pub(in crate::editor::model::navigation) fn symbol_at(
    editor: &Editor,
    position: usize,
) -> Option<String> {
    let text = editor.document.text();
    word_at(text, position).map(|word| text.slice(word).to_string())
}

/// The word at a position: the one under it or, if there is none, the one ending right there
/// (`name|(` — where the cursor is after typing a name).
pub(crate) fn word_at(text: &Rope, position: usize) -> Option<Range<usize>> {
    let is_word = |at: usize| at < text.len_chars() && char_class(text.char(at)) == CharClass::Word;
    let probe = if is_word(position) {
        position
    } else if position > 0 && is_word(position - 1) {
        position - 1
    } else {
        return None;
    };
    let word = movement::word_range_at(text, probe);
    Some(word.from()..word.to())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_at_the_cursor_includes_one_ending_there() {
        let text = Rope::from_str("sum_up(2) + b");
        assert_eq!(word_at(&text, 0), Some(0..6));
        assert_eq!(word_at(&text, 3), Some(0..6));
        // `sum_up|(`: the word ends at the cursor.
        assert_eq!(word_at(&text, 6), Some(0..6));
        assert_eq!(word_at(&text, 7), Some(7..8));
        // `) |+`: neither under nor right before the cursor.
        assert_eq!(word_at(&text, 10), None);
        assert_eq!(word_at(&text, 12), Some(12..13));
        assert_eq!(word_at(&text, 13), Some(12..13));
        assert_eq!(word_at(&Rope::new(), 0), None);
    }
}
