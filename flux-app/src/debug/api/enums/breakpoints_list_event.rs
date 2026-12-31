use crate::debug::api::BreakpointPlace;

/// What the list of breakpoints asks of who shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BreakpointsListEvent {
    /// The code there.
    Open(BreakpointPlace),
    /// Esc.
    Close,
}
