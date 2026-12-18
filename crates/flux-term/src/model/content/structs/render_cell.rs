use crate::model::content::{CellFlags, Rgb};

/// A cell to draw. Blank cells on the default background are left out of [`Content::cells`].
///
/// [`Content::cells`]: crate::Content::cells
#[derive(Debug, Clone, PartialEq)]
pub struct RenderCell {
    /// Row of the viewport (0 is the top visible row) and column.
    pub row: usize,
    pub column: usize,
    pub c: char,
    /// Combining characters drawn over `c`.
    pub zerowidth: Option<Vec<char>>,
    pub fg: Rgb,
    /// `None` is the default background: the UI leaves the cell transparent.
    pub bg: Option<Rgb>,
    pub flags: CellFlags,
}
