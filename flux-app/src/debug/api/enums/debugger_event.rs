/// What happens to the debugger of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DebuggerEvent {
    /// Breakpoints were set, changed, moved or taken away.
    BreakpointsChanged,
}
