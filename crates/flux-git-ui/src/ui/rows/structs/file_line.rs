use flux_git::FileStatus;
use gpui::{AnyElement, SharedString};

/// A changed file in a list.
pub(crate) struct FileLine {
    pub(crate) name: SharedString,
    /// Its folder, dimmed after the name; `None` — the tree above says it.
    pub(crate) dir: Option<SharedString>,
    pub(crate) status: FileStatus,
    /// How deep it is under groups and folders.
    pub(crate) indent: usize,
    /// The list has checkboxes: this file's one. A file that can't be checked has `None` and starts right away.
    pub(crate) check: Option<AnyElement>,
    /// Lines added and removed, where they are known.
    pub(crate) stats: Option<(usize, usize)>,
}
