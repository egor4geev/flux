/// What a breakpoint of the gutter looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakpointSign {
    /// Stops every time.
    Plain,
    /// Stops on a condition, or on some of the passes.
    Conditional,
    /// Prints a message and goes on.
    Message,
    /// Turned off.
    Off,
    /// The debugger didn't take it.
    Refused,
}
