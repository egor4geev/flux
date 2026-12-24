use std::path::PathBuf;

use crate::ui::turns::review::ReviewHunk;

/// A file of the turn: its text before the turn and now, and the changes between them.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::ui::turns::review) struct ReviewFile {
    pub(in crate::ui::turns::review) path: PathBuf,
    /// `None` — there was no file.
    pub(in crate::ui::turns::review) before: Option<String>,
    pub(in crate::ui::turns::review) now: Option<String>,
    pub(in crate::ui::turns::review) hunks: Vec<ReviewHunk>,
    pub(in crate::ui::turns::review) added: usize,
    pub(in crate::ui::turns::review) removed: usize,
}
