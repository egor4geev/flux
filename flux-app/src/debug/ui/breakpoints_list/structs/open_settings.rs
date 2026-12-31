use gpui::{Entity, Pixels, Point, Subscription};

use crate::debug::BreakpointSettings;

/// The settings of a breakpoint, open over the list.
pub(in crate::debug::ui::breakpoints_list) struct OpenSettings {
    pub(in crate::debug::ui::breakpoints_list) view: Entity<BreakpointSettings>,
    pub(in crate::debug::ui::breakpoints_list) position: Point<Pixels>,
    pub(in crate::debug::ui::breakpoints_list) _closed: Subscription,
}
