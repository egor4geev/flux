/// What a breakpoint can be told: one of its settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BreakpointField {
    /// It stops when an expression is true.
    #[default]
    Condition,
    /// It stops at some of the passes.
    Hits,
    /// It prints and doesn't stop.
    Message,
}
