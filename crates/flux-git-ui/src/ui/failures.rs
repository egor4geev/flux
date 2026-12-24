//! What Flux says when git couldn't do its work with a server: a dialog with one sentence, git's words behind "Details"
//! and "Try Again".
//!
//! ```text
//! failures::ask_again(&error, Some("origin"), tr("Push failed"), window, cx, move |window, cx| push(…, window, cx));
//! failures::failure_dialog(&error, None, tr("Fetch failed"))    // the dialog itself: button 0 is "Try Again"
//! ```

use flux_git::GitError;
use gpui::{App, Window};

use crate::model::failures::{GitFailure, without_progress};
use flux_base::dialog::Dialog;
use flux_base::i18n::tr;

/// The dialog about `error`; `remote` — the server it was about, `failed` — the title of a failure of no known kind.
/// "Try Again" is its first button (0).
pub(crate) fn failure_dialog(error: &GitError, remote: Option<&str>, failed: &str) -> Dialog {
    let failure = GitFailure::of(error);
    let details = match error.details() {
        Some(details) => without_progress(details),
        None => error.to_string(),
    };
    Dialog::critical(failure.title(remote, failed))
        .message(failure.sentence())
        .folded_details(details)
        .primary(tr("Try Again"))
        .cancel(tr("Cancel"))
}

/// Shows [`failure_dialog`]; "Try Again" runs `again`.
pub(crate) fn ask_again(
    error: &GitError,
    remote: Option<&str>,
    failed: &str,
    window: &mut Window,
    cx: &mut App,
    again: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let answer = failure_dialog(error, remote, failed).show(window, cx);
    window
        .spawn(cx, async move |cx| {
            if answer.await == Some(0) {
                cx.update(again).ok();
            }
        })
        .detach();
}
