use std::path::PathBuf;
use std::time::SystemTime;

/// A project of the «Projects» list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::frame::ui::start_screen) struct ProjectRow {
    pub root: PathBuf,
    pub pinned: bool,
    /// Its folder is gone (or its disk isn't connected).
    pub missing: bool,
    pub branch: Option<String>,
    pub opened: Option<SystemTime>,
}
