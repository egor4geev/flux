use crate::services::grep::FileMask;

/// Project search limits.
#[derive(Debug, Clone)]
pub struct GrepOptions {
    /// Total number of matches, after which the search stops (`truncated`).
    pub max_matches: usize,
    /// A long line (minified code) is shown as a window of this many characters around the first
    /// match. `0` means no limit.
    pub max_line_chars: usize,
    /// Larger files are skipped.
    pub max_file_bytes: u64,
    /// Only the files that fit are searched; `None` — all of them.
    pub files: Option<FileMask>,
}
