use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Entity, FocusHandle, Pixels, Subscription};

use crate::components::Segments;
use crate::context_menu::ContextMenu;

/// The state of a row whose value is chosen, not typed; kept while the row is drawn.
pub(in crate::ui::params) struct RowState {
    pub(in crate::ui::params) focus: FocusHandle,
    pub(in crate::ui::params) segments: Rc<Segments>,
    /// Where the button of the choices was drawn: their menu opens under it.
    pub(in crate::ui::params) button: Rc<Cell<Bounds<Pixels>>>,
    /// The menu was open when the mouse went down on the button: this click only closes it.
    pub(in crate::ui::params) closing: bool,
    pub(in crate::ui::params) menu: Option<(Entity<ContextMenu>, Subscription)>,
}
