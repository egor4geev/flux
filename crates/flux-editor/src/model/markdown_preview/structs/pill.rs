use std::ops::Range;

use gpui::Rgba;

/// A piece of code or a key in a line of text, drawn on a backdrop of its own: its place in the
/// text that [`with_pills`](crate::model::markdown_preview::with_pills) made room in.
#[derive(Debug, Clone, PartialEq)]
pub struct Pill {
    /// The code or the key, without the room around it.
    pub range: Range<usize>,
    /// Where its line starts: a line break in the text starts a new one.
    pub line: usize,
    /// A key (`<kbd>⌘</kbd>`), not code.
    pub key: bool,
    /// The color the code spells (`#89B4E2`), shown in a swatch before it.
    pub swatch: Option<Rgba>,
}
