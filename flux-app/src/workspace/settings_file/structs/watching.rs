use flux_fs::watch::Watcher;
use gpui::Task;

/// Keeps the watcher of the file and the task that reads it alive.
pub(in crate::workspace::settings_file) struct Watching {
    pub(in crate::workspace::settings_file) _watcher: Option<Watcher>,
    pub(in crate::workspace::settings_file) _task: Task<()>,
}
