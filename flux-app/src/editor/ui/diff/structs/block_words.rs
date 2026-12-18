use std::ops::Range;

/// Changed words of a block: (line in the block, character columns), on each side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::editor::ui::diff) struct BlockWords {
    pub(in crate::editor::ui::diff) old: Vec<(u32, Range<usize>)>,
    pub(in crate::editor::ui::diff) new: Vec<(u32, Range<usize>)>,
}
