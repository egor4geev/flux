use crate::wrap::Gap;

/// The rows of the three panes that keep them level.
#[derive(Debug, Default)]
pub struct Levels {
    /// The empty rows of the left pane, of the result and of the right one.
    pub gaps: [Vec<Gap>; 3],
    /// The first row of each block, the same on all panes, and how many rows it takes.
    pub blocks: Vec<(usize, usize)>,
}
