use std::collections::HashMap;
use std::path::PathBuf;

use flux_fs::watch::{FsChange, Watcher};
use futures::channel::mpsc::UnboundedSender;
use gpui::Task;

/// The watchers of a window's language servers.
#[derive(Default)]
pub(crate) struct WatchState {
    /// One per root of the servers that watch files.
    pub(in crate::editor::services::lsp::watch) watchers: HashMap<PathBuf, Watcher>,
    /// The watchers' events, to the coalescing task.
    pub(in crate::editor::services::lsp::watch) sender: Option<UnboundedSender<FsChange>>,
    pub(in crate::editor::services::lsp::watch) _task: Option<Task<()>>,
}
