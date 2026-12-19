use crate::model::content::Underline;

/// How a cell's text is drawn; colors are already resolved into [`RenderCell`](crate::RenderCell).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellFlags {
    pub bold: bool,
    pub italic: bool,
    pub underline: Underline,
    pub strikeout: bool,
    /// A wide character (CJK, most emoji): it takes this column and the next one.
    pub wide: bool,
}
