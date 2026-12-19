use crate::editor::model::diff::UnifiedLine;

/// The unified text: unchanged lines once; for each block, its HEAD lines, then its new lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::editor) struct Unified {
    pub(in crate::editor) text: String,
    pub(in crate::editor) lines: Vec<UnifiedLine>,
    /// The first unified line of each block.
    pub(in crate::editor) hunk_starts: Vec<usize>,
}
