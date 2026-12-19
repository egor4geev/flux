use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_lsp::lsp_types::{self, MessageType};
use flux_lsp::{Health, LanguageServer, ServerLog, ServerStatus};
use gpui::{Task, WeakEntity};

use crate::editor::Editor;
use crate::editor::model::lsp::store::{BackgroundDocument, Progress, Pull, ServerKey, Status};

pub(in crate::editor::model::lsp::store) struct Server {
    /// Unique per start: events of a server that was replaced are ignored.
    pub(in crate::editor::model::lsp::store) id: u64,
    pub(in crate::editor::model::lsp::store) key: ServerKey,
    pub(in crate::editor::model::lsp::store) status: Status,
    /// Set once the process is spawned (before `initialize` is answered).
    pub(in crate::editor::model::lsp::store) handle: Option<LanguageServer>,
    /// Editors whose documents this server serves; they are opened once it is initialized.
    pub(in crate::editor::model::lsp::store) editors: Vec<WeakEntity<Editor>>,
    /// Diagnostics published for files that are not open in an editor (`cargo check` reports the
    /// whole crate): applied when such a file is opened.
    pub(in crate::editor::model::lsp::store) unopened: HashMap<PathBuf, Vec<lsp_types::Diagnostic>>,
    /// The last diagnostics of every file as the server sent them (with `data`): the context of a
    /// code action.
    pub(in crate::editor::model::lsp::store) published:
        HashMap<PathBuf, Vec<lsp_types::Diagnostic>>,
    /// Files open on this server without an editor.
    pub(in crate::editor::model::lsp::store) background: Vec<BackgroundDocument>,
    /// Pulled diagnostics (LSP 3.17), by file: the last `resultId` and the pull waiting or in
    /// flight.
    pub(in crate::editor::model::lsp::store) pulls: HashMap<PathBuf, Pull>,
    /// Work in progress (`$/progress`), in order of start.
    pub(in crate::editor::model::lsp::store) progress: Vec<Progress>,
    /// The last error or warning the server showed (`window/showMessage`), for a few seconds.
    pub(in crate::editor::model::lsp::store) message: Option<(MessageType, String)>,
    pub(in crate::editor::model::lsp::store) message_timer: Option<Task<()>>,
    /// Started by the "Restart" command: if it turns out not to be installed, say so.
    pub(in crate::editor::model::lsp::store) announce_unavailable: bool,
    /// rust-analyzer's last `experimental/serverStatus` (part 10.5).
    pub(in crate::editor::model::lsp::store) health: Option<ServerStatus>,
    /// The project problem a notification was shown for: its repeats are not news.
    pub(in crate::editor::model::lsp::store) notified: Option<(Health, String)>,
    /// Tells the problem once the status settles ([`PROBLEM_SETTLE`]).
    ///
    /// [`PROBLEM_SETTLE`]: crate::editor::model::lsp::store::implementations::lsp_store::PROBLEM_SETTLE
    pub(in crate::editor::model::lsp::store) notify_task: Option<Task<()>>,
    /// What the server said; kept after it is gone (Show Log).
    pub(in crate::editor::model::lsp::store) log: Option<Arc<ServerLog>>,
    /// Stops an install in progress when the server is dropped (window closed, restarted).
    pub(in crate::editor::model::lsp::store) cancel: Arc<AtomicBool>,
    /// Installs and starts the server, then reads its events; dropping it stops all that.
    pub(in crate::editor::model::lsp::store) _task: Task<()>,
}
