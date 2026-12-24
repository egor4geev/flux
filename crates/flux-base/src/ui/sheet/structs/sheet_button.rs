use std::rc::Rc;

use gpui::{App, ClickEvent, SharedString, Window};

use crate::api::ButtonRole;

/// What a press does.
pub(in crate::ui::sheet) type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A button of a dialog.
pub struct SheetButton {
    pub(in crate::ui::sheet) label: SharedString,
    pub(in crate::ui::sheet) role: ButtonRole,
    /// ↵ presses it while no other button has the ring: filled, on the right.
    pub(in crate::ui::sheet) main: bool,
    pub(in crate::ui::sheet) enabled: bool,
    /// On the left of the strip, away from the others.
    pub(in crate::ui::sheet) left: bool,
    /// The ring is on it; the frame puts it on the main button of a dialog with the focus itself.
    pub(in crate::ui::sheet) ring: bool,
    pub(in crate::ui::sheet) on_click: OnClick,
}
