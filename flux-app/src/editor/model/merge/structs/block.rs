use std::ops::Range;

use flux_git::Chunk;

use crate::editor::model::merge::{Side, Take};

/// A changed region of the merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub chunk: Chunk,
    /// Its lines in the result, followed through edits.
    pub result: Range<u32>,
    pub left: Take,
    pub right: Take,
    /// The sides taken into the result, in order (the second goes after the first).
    pub order: Vec<Side>,
    /// Resolved by the magic wand: the merged text.
    pub merged: Option<String>,
}
