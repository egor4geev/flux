use std::sync::Arc;

use flux_git::Hunk;

use crate::model::diff::BlockWords;

// --- The model: the compared texts and their blocks ---

/// The compared texts (without `\r` before `\n`) and their changed blocks.
pub struct DiffModel {
    pub(crate) base: Arc<str>,
    pub(crate) text: Arc<str>,
    pub(crate) hunks: Vec<Hunk>,
    /// The changed words of each block (empty but for modified blocks), index-aligned with `hunks`.
    pub(crate) words: Vec<BlockWords>,
}
