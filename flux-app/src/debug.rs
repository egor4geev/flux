//! Debugging the project's programs and tests: the breakpoints of the window's project, kept with
//! its state, in the gutters of its files, in their list and in the settings of each.

pub(crate) mod actions;
pub(crate) mod api;
mod model {
    pub(super) mod breakpoint_rows;
    pub(super) mod breakpoint_texts;
    pub(crate) mod debugger;
}
mod services {
    pub(super) mod missing_files;
}
mod ui {
    pub(super) mod breakpoint_settings;
    pub(super) mod breakpoints_list;
    pub(super) mod marks;
}

pub(crate) use model::debugger::Debugger;
pub(crate) use ui::breakpoint_settings::{BreakpointSettings, SETTINGS_HEIGHT};
pub(crate) use ui::breakpoints_list::{BreakpointsList, BreakpointsWindow};
pub(crate) use ui::marks::BreakpointMarks;
