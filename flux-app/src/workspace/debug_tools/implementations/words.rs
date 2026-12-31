//! Why an action of the agent wasn't done, for more than one of the tools.

/// The debugging a call was about isn't there any more.
pub(in crate::workspace::debug_tools) const GONE: &str = "This debugging is over: the user stopped it or another one took its place. \
    Don't start it again unless they ask for it.";
/// The user drives.
pub(in crate::workspace::debug_tools) const TAKEN: &str = "The user has taken the debugging over and drives it now; your action wasn't \
    done. End your turn: they will give it back and tell you. Reading still works.";
/// The place a value was asked for isn't the program's any more.
pub(in crate::workspace::debug_tools) const MOVED: &str = "The program went on in the meantime. debug_get_stack_trace shows where it is \
    now.";

/// The user agrees to an expression, and the debugger would do something else.
pub(in crate::workspace::debug_tools) const NOT_AN_EXPRESSION: &str = "This is a command of the \
    debugger, not an expression of the program. Supply an expression.";
