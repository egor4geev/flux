use std::ops::Range;

/// Lines both sides have alike, folded into one row: on the left, and the same lines on the right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    pub old: Range<u32>,
    pub new: Range<u32>,
}
