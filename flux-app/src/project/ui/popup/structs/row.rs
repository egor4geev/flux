use std::path::PathBuf;

/// A project of the popup, before it is looked at on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::project::ui::popup) struct Row {
    pub(in crate::project::ui::popup) path: PathBuf,
    /// The window's own project.
    pub(in crate::project::ui::popup) current: bool,
    /// Another Flux window has it: opening it brings that window forward.
    pub(in crate::project::ui::popup) open_elsewhere: bool,
}
