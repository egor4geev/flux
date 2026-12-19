use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyElement, EntityId, ScrollHandle};

use crate::base::ui::tab_strip::State;

/// The element of a tab ([`TabStrip::tab`](crate::base::ui::tab_strip::structs::tab_strip::TabStrip::tab)): measures the tab's place after layout and paints it
/// moved by its glide (paint only: the mouse finds the tab where it is laid out).
pub(in crate::base::ui::tab_strip) struct Slot {
    pub(in crate::base::ui::tab_strip) id: EntityId,
    pub(in crate::base::ui::tab_strip) state: Rc<RefCell<State>>,
    pub(in crate::base::ui::tab_strip) scroll: ScrollHandle,
    pub(in crate::base::ui::tab_strip) element: Option<AnyElement>,
}
