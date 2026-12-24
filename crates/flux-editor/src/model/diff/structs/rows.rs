use flux_git::Hunk;

use crate::model::diff::Fold;

/// What the rows of a frame are made of.
#[derive(Debug, Default)]
pub struct Rows {
    /// The blocks over the texts as they are now, index-aligned with the model's: moved by the edits
    /// it hasn't seen yet.
    pub(crate) hunks: Vec<Hunk>,
    /// The row each of them starts at, the same on both sides.
    pub(crate) tops: Vec<usize>,
    /// What didn't change and is folded, each with its row.
    pub(crate) folds: Vec<(Fold, usize)>,
}
