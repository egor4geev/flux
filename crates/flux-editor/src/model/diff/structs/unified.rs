use crate::model::diff::UnifiedLine;

/// The unified text: unchanged lines once; for each block, its HEAD lines, then its new lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unified {
    pub(crate) text: String,
    pub(crate) lines: Vec<UnifiedLine>,
    /// The first unified line of each block.
    pub(crate) hunk_starts: Vec<usize>,
}
