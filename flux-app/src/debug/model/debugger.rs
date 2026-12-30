//! The debugger of a window: its project's breakpoints, whether something is debugged or not.

mod structs {
    pub(super) mod debugger;
}

mod implementations {
    mod debugger;
}

pub(crate) use structs::debugger::Debugger;
