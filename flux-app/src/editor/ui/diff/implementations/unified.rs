use flux_git::Hunk;

use crate::editor::ui::diff::{Unified, UnifiedLine};

impl Unified {
    /// The unified line showing working copy line `new` (the first line of the next block when the
    /// line is gone).
    pub(in crate::editor::ui::diff) fn line_of_new(&self, new: u32) -> usize {
        self.lines
            .iter()
            .position(|line| match line {
                UnifiedLine::Context { new: n, .. } | UnifiedLine::Added { new: n, .. } => {
                    *n >= new
                }
                UnifiedLine::Removed { .. } => false,
            })
            .unwrap_or(self.lines.len().saturating_sub(1))
    }

    /// The working copy line a unified line stands for: a removed line — where its block is.
    pub(in crate::editor::ui::diff) fn new_line_of(&self, line: usize, hunks: &[Hunk]) -> u32 {
        match self.lines.get(line) {
            Some(UnifiedLine::Context { new, .. } | UnifiedLine::Added { new, .. }) => *new,
            Some(UnifiedLine::Removed { hunk, .. }) => hunks[*hunk].new.start,
            None => 0,
        }
    }
}
