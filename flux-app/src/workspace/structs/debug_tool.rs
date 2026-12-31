use gpui::Entity;

use crate::debug::{BreakpointMarks, Debugger};

/// Debugging in the window.
pub(in crate::workspace) struct DebugTool {
    pub(in crate::workspace) debugger: Entity<Debugger>,
    /// The breakpoints in the gutters of the documents.
    pub(in crate::workspace) marks: Entity<BreakpointMarks>,
}
