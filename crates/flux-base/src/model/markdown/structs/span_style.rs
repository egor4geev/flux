#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpanStyle {
    pub code: bool,
    pub bold: bool,
    pub italic: bool,
    /// Link text: drawn in the accent color, the target is not shown (it is the span's `target`).
    pub link: bool,
    /// A key (`<kbd>⌘</kbd>`, documents only): on a keycap's background.
    pub kbd: bool,
    /// `~~struck out~~` (documents only).
    pub strike: bool,
}
