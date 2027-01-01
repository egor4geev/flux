//! The settings of a breakpoint, at the breakpoint itself: when it stops, on which passes, what it
//! prints, whether it is on. A new one is set only when they are saved.

mod structs {
    pub(super) mod breakpoint_settings;
}

mod implementations {
    pub(super) mod breakpoint_settings;
}

pub(crate) use implementations::breakpoint_settings::SETTINGS_HEIGHT;
pub(crate) use structs::breakpoint_settings::BreakpointSettings;
