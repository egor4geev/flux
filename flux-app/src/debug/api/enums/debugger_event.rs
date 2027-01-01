use flux_dap::DebugRequest;

use crate::run::api::StartedBy;

/// What happens to the debugger of a window.
#[derive(Clone, Debug)]
pub(crate) enum DebuggerEvent {
    /// Something kept with the project's state is another: a breakpoint was set, changed, moved or
    /// taken away, an expression is watched, other exceptions are stopped at.
    KeptChanged,
    /// A session has begun.
    Started,
    /// The program stands at a new place. `aside` — by a step; anything else may have come while the
    /// user was in another application. `followed` — they have just made it go one step and wait
    /// for where it comes to.
    Stood { aside: bool, followed: bool },
    /// The user has chosen another call to look at.
    Looked,
    /// Another line is to be shown in the code, or none, or other values at the lines.
    Moved,
    /// Something was printed: nothing else has changed.
    Printed,
    /// The session has ended by itself; what it printed stays.
    Ended,
    /// There is no session any more.
    Closed,
    /// The session has ended to begin once more with this.
    Again(Box<DebugRequest>, StartedBy),
}
