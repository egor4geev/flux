use gpui::{Action, Hsla};

use crate::base::icons::IconName;

/// A quick action: label, icon, tile tint, and the window action.
pub(in crate::frame::ui::start_screen) struct QuickAction {
    pub(in crate::frame::ui::start_screen) id: &'static str,
    pub(in crate::frame::ui::start_screen) label: &'static str,
    pub(in crate::frame::ui::start_screen) icon: IconName,
    pub(in crate::frame::ui::start_screen) hue: Hsla,
    pub(in crate::frame::ui::start_screen) action: Box<dyn Action>,
    /// Without a project root the action makes no sense (search, tree), so it is not shown.
    pub(in crate::frame::ui::start_screen) needs_project: bool,
}
