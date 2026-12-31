use std::collections::HashMap;

use flux_dap::{BreakpointAnswer, BreakpointId, BreakpointStore};

/// Debugging in a window.
#[derive(Default)]
pub(crate) struct Debugger {
    pub(in crate::debug::model::debugger) breakpoints: BreakpointStore,
    /// What the debugger said of them, while something is debugged.
    pub(in crate::debug::model::debugger) answers: HashMap<BreakpointId, BreakpointAnswer>,
}
