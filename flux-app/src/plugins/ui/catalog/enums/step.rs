use std::path::PathBuf;

/// A step of a download, sent to the window's task.
pub(in crate::plugins::ui::catalog) enum Step {
    Progress,
    Done(Result<PathBuf, String>),
}
