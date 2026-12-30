//! Debugging the project's programs and tests: the breakpoints of the window's project, kept with
//! its state.

pub(crate) mod api;
mod model {
    pub(crate) mod debugger;
}

pub(crate) use model::debugger::Debugger;
