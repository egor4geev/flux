use std::path::PathBuf;

pub(crate) enum DiffPaneEvent {
    /// The diff is with the file as it is now: the workspace has its editor, or opens one.
    Working(PathBuf),
}
