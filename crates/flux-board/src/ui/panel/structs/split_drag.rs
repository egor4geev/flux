/// Active split-divider drag between conversation and board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitDrag {
    /// True for `Placement::Top` (row-resize), false for `Placement::Side` (col-resize).
    pub vertical: bool,
}
