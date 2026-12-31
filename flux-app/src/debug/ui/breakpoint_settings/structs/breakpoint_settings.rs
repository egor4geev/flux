use std::rc::Rc;

use flux_dap::BreakpointId;
use gpui::{Entity, FocusHandle, Subscription};

use crate::base::components::Segments;
use crate::base::input::TextInput;
use crate::debug::Debugger;
use crate::debug::api::{BreakpointField, BreakpointPlace};

/// The settings of a breakpoint while they are open.
pub(crate) struct BreakpointSettings {
    pub(in crate::debug::ui::breakpoint_settings) debugger: Entity<Debugger>,
    pub(in crate::debug::ui::breakpoint_settings) place: BreakpointPlace,
    /// `None` — there is none yet.
    pub(in crate::debug::ui::breakpoint_settings) id: Option<BreakpointId>,
    /// The field in sight.
    pub(in crate::debug::ui::breakpoint_settings) field: BreakpointField,
    /// The texts of the three fields, in the order of the segments.
    pub(in crate::debug::ui::breakpoint_settings) inputs: [Entity<TextInput>; 3],
    pub(in crate::debug::ui::breakpoint_settings) enabled: bool,
    /// Saved, or closed without it: what comes after changes nothing.
    pub(in crate::debug::ui::breakpoint_settings) done: bool,
    pub(in crate::debug::ui::breakpoint_settings) segments: Rc<Segments>,
    pub(in crate::debug::ui::breakpoint_settings) focus: FocusHandle,
    pub(in crate::debug::ui::breakpoint_settings) switch_focus: FocusHandle,
    pub(in crate::debug::ui::breakpoint_settings) _subscriptions: Vec<Subscription>,
}
