//! Events from a running language server.

use lsp_types::PublishDiagnosticsParams;

use crate::{ApplyEdit, ServerStatus};

/// What a server tells us without being asked.
#[derive(Debug, Clone)]
pub enum ServerEvent {
    /// `initialize` answered and `initialized` sent: documents can be opened, requests made.
    Initialized,
    Diagnostics(PublishDiagnosticsParams),
    /// `$/progress` (work done): `title` from begin, `message`/`percentage` from report; `done`
    /// on end.
    Progress {
        token: String,
        title: Option<String>,
        message: Option<String>,
        percentage: Option<u32>,
        done: bool,
    },
    /// `window/showMessage` (errors and warnings worth showing).
    Message {
        kind: lsp_types::MessageType,
        text: String,
    },
    /// The process exited or the connection broke; `reason` is for the status bar (last stderr
    /// line or exit status). Later requests fail with [`crate::RequestError::Exited`].
    Exited {
        reason: String,
    },
    /// `workspace/applyEdit`: the server asks to apply an edit (mostly while it runs the command of
    /// a code action). The answer goes back through [`ApplyEdit::respond`].
    ApplyEdit(ApplyEdit),
    /// rust-analyzer's `experimental/serverStatus`: whether it could load the project, and whether
    /// it is busy.
    Status(ServerStatus),
    /// The server registered or dropped watchers of files: [`crate::LanguageServer::watches_files`] may
    /// have changed.
    WatchersChanged,
    /// `workspace/diagnostic/refresh`: the pulled diagnostics of the open documents are stale
    /// (the project's configuration changed) — pull them again.
    DiagnosticsRefresh,
}
