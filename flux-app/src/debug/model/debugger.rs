//! The debugger of a window: its project's breakpoints, whether something is debugged or not, and the
//! session. There is one at a time; what it does goes on whether its panel is shown or not.

mod structs {
    pub(super) mod adapters;
    pub(super) mod debugger;
    pub(super) mod empty_scopes;
    pub(super) mod held;
    pub(super) mod living;
    pub(super) mod session;
    pub(super) mod stack;
}

mod enums {
    pub(super) mod awaited;
    pub(super) mod pace;
}

mod implementations {
    mod adapters;
    mod agent_points;
    mod awaited;
    mod commands;
    mod counting;
    mod debugger;
    mod driving;
    mod empty_scopes;
    mod ending;
    mod events;
    mod held;
    mod session;
    #[cfg(test)]
    mod session_tests;
    mod starting;
    mod tools;
}

use enums::awaited::Awaited;
pub(crate) use enums::pace::Pace;
use structs::adapters::Adapters;
pub(crate) use structs::debugger::Debugger;
use structs::empty_scopes::EmptyScopes;
use structs::held::Held;
use structs::living::Living;
pub(crate) use structs::session::Session;
pub(crate) use structs::stack::Stack;
