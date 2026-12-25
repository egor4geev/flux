use crate::wrap::Gap;

/// The empty rows that keep the two sides level.
#[derive(Debug, Default)]
pub struct Levels {
    pub left: Vec<Gap>,
    pub right: Vec<Gap>,
    /// How many rows each block takes, the same on both sides.
    pub heights: Vec<usize>,
}
