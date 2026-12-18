// --- The unified text ---

/// A line of the unified text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::diff) enum UnifiedLine {
    /// Unchanged: its numbers in HEAD and in the working copy.
    Context { old: u32, new: u32 },
    /// A HEAD line of block `hunk`.
    Removed { old: u32, hunk: usize },
    /// A working copy line of block `hunk`.
    Added { new: u32, hunk: usize },
}
