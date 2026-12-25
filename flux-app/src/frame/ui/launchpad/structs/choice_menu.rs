use std::rc::Rc;

use gpui::{App, FocusHandle, ScrollHandle, SharedString};

use crate::frame::ui::launchpad::ChoiceRow;

/// Reads the rows of a menu as they are now.
type Rows = Rc<dyn Fn(&App) -> Vec<ChoiceRow>>;

/// A small menu whose rows are read anew as it is drawn: a list of switches shows each change at
/// once. The strips' "…", the menu of a tool's button, the list of the status bar's items.
pub struct ChoiceMenu {
    pub(in crate::frame::ui::launchpad) title: SharedString,
    pub(in crate::frame::ui::launchpad) rows: Rows,
    /// The row under the keyboard.
    pub(in crate::frame::ui::launchpad) selected: Option<usize>,
    pub(in crate::frame::ui::launchpad) scroll: ScrollHandle,
    pub(in crate::frame::ui::launchpad) focus_handle: FocusHandle,
}
