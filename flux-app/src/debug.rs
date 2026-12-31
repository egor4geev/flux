//! Debugging the project's programs and tests: the breakpoints of the window's project, kept with
//! its state, in the gutters of its files, in their list and in the settings of each.

pub(crate) mod actions;
pub(crate) mod api;
mod model {
    pub(super) mod asked;
    pub(super) mod breakpoint_rows;
    pub(super) mod breakpoint_texts;
    pub(super) mod console_text;
    pub(super) mod core_words;
    pub(super) mod counting;
    pub(crate) mod debugger;
    pub(super) mod failures;
    pub(crate) mod for_agents;
    pub(crate) mod inline_values;
    pub(super) mod scope_names;
    pub(super) mod stack_rows;
    pub(super) mod states;
    pub(super) mod values;
}
mod services {
    pub(super) mod missing_files;
}
mod ui {
    pub(super) mod breakpoint_settings;
    pub(super) mod breakpoints_list;
    pub(super) mod marks;
    pub(super) mod panel;
}

pub(crate) use model::debugger::{Debugger, Pace, Session, Stack};
pub(crate) use model::for_agents;
pub(crate) use model::inline_values;
pub(crate) use ui::breakpoint_settings::{BreakpointSettings, SETTINGS_HEIGHT};
pub(crate) use ui::breakpoints_list::{BreakpointsList, BreakpointsWindow};
pub(crate) use ui::marks::BreakpointMarks;
pub(crate) use ui::panel::DebugPanel;
