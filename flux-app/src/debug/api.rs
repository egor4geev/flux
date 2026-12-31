//! What debugging shares with the window: what is kept with the project's state, what happens to
//! it, and what the gutters and the list ask of the window.

mod enums {
    pub(super) mod breakpoint_field;
    pub(super) mod breakpoints_list_event;
    pub(super) mod debug_panel_event;
    pub(super) mod debugger_event;
}

mod structs {
    pub(super) mod agent_driver;
    pub(super) mod breakpoint_place;
    pub(super) mod saved_debug;
}

pub(crate) use enums::breakpoint_field::BreakpointField;
pub(crate) use enums::breakpoints_list_event::BreakpointsListEvent;
pub(crate) use enums::debug_panel_event::DebugPanelEvent;
pub(crate) use enums::debugger_event::DebuggerEvent;
pub(crate) use structs::agent_driver::AgentDriver;
pub(crate) use structs::breakpoint_place::BreakpointPlace;
pub(crate) use structs::saved_debug::SavedDebug;
