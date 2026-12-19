use std::ops::Range;

use crate::editor::model::merge::Block;

/// The three texts (without `\r` before `\n`), their blocks, and the result as it was opened.
pub(crate) struct MergeModel {
    pub(in crate::editor::model::merge) base: String,
    pub(in crate::editor::model::merge) ours: String,
    pub(in crate::editor::model::merge) theirs: String,
    pub(in crate::editor::model::merge) base_lines: Vec<Range<usize>>,
    pub(in crate::editor::model::merge) ours_lines: Vec<Range<usize>>,
    pub(in crate::editor::model::merge) theirs_lines: Vec<Range<usize>>,
    pub blocks: Vec<Block>,
    /// The result as the tool opened it: every non-conflicting change applied.
    pub initial: String,
}
