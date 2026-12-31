/// What a breakpoint looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakpointKind {
    Plain,
    /// It has a condition or counts its passes.
    Conditional,
    /// It prints instead of stopping.
    Logpoint,
}
