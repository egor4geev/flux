/// Where a line of one of the compared texts is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// In a changed block, or right after the place the other side's lines are missing from.
    Block(usize),
    /// Among the lines both sides have: `old` — its line on the left, `next` — the first block after
    /// it.
    Same { old: u32, next: usize },
}
