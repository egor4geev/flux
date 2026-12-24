use std::ops::Range;

use crate::model::merge::Block;

/// The three texts (without `\r` before `\n`), their blocks, and the result as it was opened.
pub struct MergeModel {
    pub(in crate::model::merge) base: String,
    pub(in crate::model::merge) ours: String,
    pub(in crate::model::merge) theirs: String,
    pub(in crate::model::merge) base_lines: Vec<Range<usize>>,
    pub(in crate::model::merge) ours_lines: Vec<Range<usize>>,
    pub(in crate::model::merge) theirs_lines: Vec<Range<usize>>,
    pub blocks: Vec<Block>,
    /// The result as the tool opened it: the base, with what both sides did alike.
    pub initial: String,
}
