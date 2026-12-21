use std::ops::Range;

/// Changed words of a block: (line in the block, character columns), on each side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockWords {
    pub(crate) old: Vec<(u32, Range<usize>)>,
    pub(crate) new: Vec<(u32, Range<usize>)>,
}
