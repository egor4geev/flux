use std::collections::HashMap;
use std::path::PathBuf;

use flux_dap::Place;
use gpui::Entity;

use crate::debug::{BreakpointMarks, DebugPanel, Debugger};

/// Debugging in the window.
pub(in crate::workspace) struct DebugTool {
    /// The session, the breakpoints and all that is kept of them with the project.
    pub(in crate::workspace) debugger: Entity<Debugger>,
    /// The breakpoints in the gutters of the documents.
    pub(in crate::workspace) marks: Entity<BreakpointMarks>,
    /// The panel (⌘5), over the run panel; the session goes on without it.
    pub(in crate::workspace) panel: Entity<DebugPanel>,
    pub(in crate::workspace) open: bool,
    /// The line shown in the code as the one the program stands at, and whether it is there itself.
    pub(in crate::workspace) shown: Option<(Place, bool)>,
    /// The files behind the links, as the disk had them when they were met in this session: a step
    /// doesn't ask it once more.
    pub(in crate::workspace) real_paths: HashMap<PathBuf, PathBuf>,
}
