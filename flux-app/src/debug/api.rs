//! What debugging shares with the window: what is kept with the project's state, and what happens
//! to it.

mod enums {
    pub(super) mod debugger_event;
}

mod structs {
    pub(super) mod saved_debug;
}

pub(crate) use enums::debugger_event::DebuggerEvent;
pub(crate) use structs::saved_debug::SavedDebug;
