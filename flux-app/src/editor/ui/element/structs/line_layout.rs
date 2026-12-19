use gpui::ShapedLine;

/// A shaped single line with its column mapping: the text field ([`crate::base::input`]) lays its one
/// line out with it.
pub struct LineLayout {
    pub shaped: ShapedLine,
    /// Byte offset within the displayed line for each column (+ the end). The displayed line
    /// differs from the source line: tabs are expanded to spaces.
    pub char_to_byte: Vec<usize>,
}
