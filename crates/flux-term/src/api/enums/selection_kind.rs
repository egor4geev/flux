/// What a mouse selection takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionKind {
    /// Cell by cell (a drag).
    Simple,
    /// Whole words (a double click).
    Word,
    /// Whole lines (a triple click).
    Line,
    /// A rectangle (⌥-drag).
    Block,
}
