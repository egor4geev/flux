use gpui::{Entity, Subscription};

use crate::debug::BreakpointsList;

/// The list of breakpoints as a popup of the window.
pub(crate) struct BreakpointsWindow {
    pub(in crate::debug::ui::breakpoints_list) list: Entity<BreakpointsList>,
    pub(in crate::debug::ui::breakpoints_list) _events: Subscription,
}
