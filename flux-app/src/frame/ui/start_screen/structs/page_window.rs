use gpui::SharedString;

use crate::plugins::ToggleToolWindow;

/// A plugin's large window (API 0.12) as a button of the page's header: with no project there are no
/// strips to open it from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageWindow {
    pub(in crate::frame::ui::start_screen) title: SharedString,
    pub(in crate::frame::ui::start_screen) icon: SharedString,
    pub(in crate::frame::ui::start_screen) opens: ToggleToolWindow,
}
