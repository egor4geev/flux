use gpui::SharedString;

use crate::frame::ui::launchpad::DropPlace;

/// What the strips of a window remember while a tool's button is dragged.
#[derive(Default)]
pub struct Strips {
    /// The id of the button being dragged: a side without buttons offers its place meanwhile.
    pub(in crate::frame::ui::launchpad) dragged: Option<SharedString>,
    /// Where it would land: the strip shows a marker there.
    pub(in crate::frame::ui::launchpad) drop: Option<DropPlace>,
}
