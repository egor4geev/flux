use std::sync::Arc;

use flux_git::Hunk;

use crate::editor::ui::diff::BlockWords;

// --- The model: the compared texts and their blocks ---

/// The compared texts (without `\r` before `\n`) and their changed blocks.
pub(in crate::editor::ui::diff) struct DiffModel {
    pub(in crate::editor::ui::diff) base: Arc<str>,
    pub(in crate::editor::ui::diff) text: Arc<str>,
    pub(in crate::editor::ui::diff) hunks: Vec<Hunk>,
    /// The changed words of each block (empty but for modified blocks), index-aligned with `hunks`.
    pub(in crate::editor::ui::diff) words: Vec<BlockWords>,
}
