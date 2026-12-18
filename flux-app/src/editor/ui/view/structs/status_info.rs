use gpui::SharedString;

/// Document status for the window's status bar: position, cursors, language, line endings, and a
/// message (I/O error, etc.).
pub(crate) struct StatusInfo {
    pub message: Option<SharedString>,
    /// Line and column, 1-based.
    pub line: usize,
    pub column: usize,
    pub cursors: usize,
    pub language: String,
    pub line_ending: &'static str,
}
