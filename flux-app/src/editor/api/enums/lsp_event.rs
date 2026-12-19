//! What the language servers (`editor::lsp`) ask the window to tell the user or to apply.

use flux_lsp::{ApplyEdit, LanguageServer};

use crate::base::notifications::Notification;

/// What the window tells the user about the servers: installed, failed to install, stopped, an
/// error the server showed; and an edit a server asks the window to apply.
pub enum LspEvent {
    Notify(Notification),
    /// The project problem of the server `server` (name) is over — loaded, restarted, stopped: its
    /// notification goes ([`status::is_problem_of`]).
    ///
    /// [`status::is_problem_of`]: crate::editor::lsp::status::is_problem_of
    Resolved {
        server: String,
    },
    /// `workspace/applyEdit` of `server` (a code action's command): the window applies it and
    /// answers the request.
    ApplyEdit {
        server: LanguageServer,
        request: ApplyEdit,
    },
}
