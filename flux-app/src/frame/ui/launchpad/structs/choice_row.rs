use std::rc::Rc;

use gpui::{App, SharedString, Window};

/// What a choice does.
pub type Choose = Rc<dyn Fn(&mut Window, &mut App)>;

/// A row of a [`ChoiceMenu`](crate::frame::ui::launchpad::ChoiceMenu).
#[derive(Clone)]
pub struct ChoiceRow {
    pub label: SharedString,
    /// The asset path of the icon.
    pub icon: Option<SharedString>,
    /// A check mark before the label, or the room for one.
    pub checked: Option<bool>,
    pub keys: Option<SharedString>,
    /// The menu stays after the choice: a list of switches.
    pub stays: bool,
    /// A line above the row.
    pub divided: bool,
    pub choose: Choose,
    /// The check mark at the end of the row, a button of its own: the tool is on a strip.
    pub pinned: Option<(bool, Choose)>,
}
