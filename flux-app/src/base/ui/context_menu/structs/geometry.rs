use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{Bounds, Pixels};

/// Where the menu was drawn in the last frame (window coordinates): the child menu is placed next
/// to its item, and a click inside the child is not a click outside the menu.
#[derive(Default)]
pub(in crate::base::ui::context_menu) struct Geometry {
    pub(in crate::base::ui::context_menu) panel: Cell<Option<Bounds<Pixels>>>,
    pub(in crate::base::ui::context_menu) items: RefCell<HashMap<usize, Bounds<Pixels>>>,
    /// The open child menu: its item, and its bounds.
    pub(in crate::base::ui::context_menu) child: Cell<Option<(usize, Bounds<Pixels>)>>,
}
