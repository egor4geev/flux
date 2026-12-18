use std::ops::Range;

use flux_git::Hunk;

/// The popup of one change.
pub(in crate::editor::ui::git_gutter) struct ChangePopup {
    pub(in crate::editor::ui::git_gutter) hunk: Hunk,
    /// The number of the change among all, from 1, and how many there are.
    pub(in crate::editor::ui::git_gutter) number: usize,
    pub(in crate::editor::ui::git_gutter) total: usize,
    /// The HEAD lines the change replaced (tabs expanded, no final line break); empty for added
    /// lines.
    pub(in crate::editor::ui::git_gutter) old_text: String,
    /// The same as in HEAD, for Copy.
    pub(in crate::editor::ui::git_gutter) old_raw: String,
    /// Changed words of a modified block: byte ranges in `old_text`.
    pub(in crate::editor::ui::git_gutter) changed: Vec<Range<usize>>,
}
