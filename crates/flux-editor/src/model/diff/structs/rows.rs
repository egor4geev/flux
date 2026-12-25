use std::ops::Range;

use flux_git::Hunk;

use crate::model::diff::Fold;

/// What the rows of a frame are made of.
#[derive(Debug, Default)]
pub struct Rows {
    /// The blocks over the texts as they are now, index-aligned with the model's: moved by the edits
    /// it hasn't seen yet.
    pub(crate) hunks: Vec<Hunk>,
    /// The rows each of them takes, the same on both sides.
    pub(crate) blocks: Vec<Range<usize>>,
    /// What didn't change and is folded, each with its row.
    pub(crate) folds: Vec<(Fold, usize)>,
}
