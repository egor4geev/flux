use std::ops::Range;

/// A line with matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMatch {
    /// Zero-based line number (lines are separated by `\n`).
    pub line: usize,
    /// Line text without the trailing newline. For a long line, a window of
    /// [`GrepOptions::max_line_chars`](crate::GrepOptions::max_line_chars) characters around the first match.
    pub text: String,
    /// Column (in characters) where `text` starts within the real line: greater than zero if the
    /// start of the line was cut off by the window.
    pub column_offset: usize,
    /// Matches: columns in characters within `text`, in ascending order. Those that fall outside
    /// the window are clipped at its edge or dropped.
    pub ranges: Vec<Range<usize>>,
}
