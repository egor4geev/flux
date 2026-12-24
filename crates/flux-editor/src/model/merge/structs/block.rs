use std::ops::Range;

use flux_git::Chunk;

use crate::model::merge::{Side, Take};

/// A changed region of the merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub chunk: Chunk,
    /// Its lines in the result, followed through edits.
    pub result: Range<u32>,
    pub left: Take,
    pub right: Take,
    /// The sides taken into the result, in order (the second goes after the first).
    pub order: Vec<Side>,
    /// The changes of both sides merged word by word: the text.
    pub merged: Option<String>,
    /// Its text in the result was typed by hand: that is the decision.
    pub edited: bool,
}
