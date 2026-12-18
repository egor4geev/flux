/// A single selection: from `anchor` (where it started) to `head` (where the cursor is). Empty when
/// `anchor == head`, in which case it is just a cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub anchor: usize,
    pub head: usize,
    /// The column the cursor aims for when moving up/down: when passing through a short line, it
    /// does not forget the original column.
    pub goal_column: Option<usize>,
}
