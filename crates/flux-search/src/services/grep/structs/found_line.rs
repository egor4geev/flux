use crate::services::grep::LineMatch;

/// A line with matches and their actual number (some may not have fit in the window).
pub(in crate::services::grep) struct FoundLine {
    pub(in crate::services::grep) line: LineMatch,
    pub(in crate::services::grep) count: usize,
}
