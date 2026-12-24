use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, FocusHandle, Pixels};

/// The button a font is chosen by.
pub(in crate::frame::ui::settings_look) struct FontButton {
    pub(in crate::frame::ui::settings_look) focus: FocusHandle,
    /// Where it was drawn: the list opens under it.
    pub(in crate::frame::ui::settings_look) place: Rc<Cell<Bounds<Pixels>>>,
    /// The mouse went down on it while its list was open: the click that follows only closes the list.
    pub(in crate::frame::ui::settings_look) closing: bool,
}
