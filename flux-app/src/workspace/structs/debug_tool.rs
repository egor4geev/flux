use gpui::Entity;

use crate::debug::Debugger;

/// Debugging in the window.
pub(in crate::workspace) struct DebugTool {
    pub(in crate::workspace) debugger: Entity<Debugger>,
}
