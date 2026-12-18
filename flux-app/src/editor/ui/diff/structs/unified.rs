use crate::editor::ui::diff::UnifiedLine;

/// The unified text: unchanged lines once; for each block, its HEAD lines, then its new lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::editor::ui::diff) struct Unified {
    pub(in crate::editor::ui::diff) text: String,
    pub(in crate::editor::ui::diff) lines: Vec<UnifiedLine>,
    /// The first unified line of each block.
    pub(in crate::editor::ui::diff) hunk_starts: Vec<usize>,
}
