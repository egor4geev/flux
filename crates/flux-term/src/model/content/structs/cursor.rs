use crate::model::content::CursorShape;

/// The cursor in viewport coordinates; absent when it is hidden or scrolled out of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub column: usize,
    pub shape: CursorShape,
    /// The cursor is on a wide character: it covers two columns.
    pub wide: bool,
}
