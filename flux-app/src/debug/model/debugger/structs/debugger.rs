use flux_dap::BreakpointStore;

/// Debugging in a window.
#[derive(Default)]
pub(crate) struct Debugger {
    pub(in crate::debug::model::debugger) breakpoints: BreakpointStore,
}
