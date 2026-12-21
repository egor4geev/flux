/// A point in the grid. `line` 0 is the top of the screen (the live area, not scrolled back);
/// scrollback lines are negative. Columns count cells, so a wide character takes two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct GridPoint {
    pub line: i32,
    pub column: usize,
}
