use gpui::Background;

/// A place of a document its host draws apart (the diff viewer): from `line` on, `hides` lines aren't
/// drawn, and `rows` empty rows are in their place. With nothing hidden, the empty rows come before
/// `line`; past the last line, after the text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    pub line: usize,
    pub hides: usize,
    pub rows: usize,
    /// What the empty rows are filled with.
    pub fill: Option<Background>,
}
