//! `service` (API 0.5): messages between a plugin's service and its windows' instances
//! ([`crate::model::services`]); and what the service's calls of window-only interfaces become — it has
//! no window: documents, the project, tool windows, questions, pickers, terminals, proposals,
//! Git, problems, links, Claude, contexts, commands and the status bar fail or do nothing there,
//! with a line in the plugin's log. Its notifications, the `status` lines of its settings page,
//! its settings, opening a link or copying text, Claude for remote work and the window a task's
//! action runs in go on to the app ([`HostState::call`]).

/// The code, by purpose: the WIT interfaces answered for the plugin's `State`, `HostState`'s
/// methods (named as its file), the functions.
mod implementations {
    pub(super) mod host_state;
    pub(super) mod replies;
    pub(super) mod service_host;
}

pub(crate) use implementations::replies::NO_WINDOW;

use implementations::replies::{editor_reply, window_call_name, window_reply};
