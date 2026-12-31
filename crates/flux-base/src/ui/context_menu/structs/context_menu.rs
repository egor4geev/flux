use std::rc::Rc;

use gpui::{FocusHandle, ScrollHandle, SharedString, Task};

use crate::motion::Leaving;
use crate::ui::context_menu::{Geometry, Item, Open, ShownChild};

pub struct ContextMenu {
    /// A title above the items (the menu of version control operations).
    pub(in crate::ui::context_menu) title: Option<SharedString>,
    pub(in crate::ui::context_menu) items: Vec<Item>,
    /// The item selected with the arrow keys; the mouse highlights its own item on its own.
    pub(in crate::ui::context_menu) selected: Option<usize>,
    /// ↵ with nothing selected runs the first item.
    pub(in crate::ui::context_menu) enter_runs_first: bool,
    pub(in crate::ui::context_menu) open: Option<Open>,
    /// The submenu drawn in the last frame…
    pub(in crate::ui::context_menu) shown_child: Option<ShownChild>,
    /// …and the one that closed, fading out.
    pub(in crate::ui::context_menu) leaving_child: Option<Leaving<ShownChild>>,
    /// The item under the pointer and what resting on it will do (open its submenu, close one).
    pub(in crate::ui::context_menu) hovered: Option<usize>,
    pub(in crate::ui::context_menu) hover_task: Option<Task<()>>,
    pub(in crate::ui::context_menu) geometry: Rc<Geometry>,
    /// The rows of the menu, and those of the open submenu, where the window is too low for them.
    pub(in crate::ui::context_menu) scroll: ScrollHandle,
    pub(in crate::ui::context_menu) child_scroll: ScrollHandle,
    pub(in crate::ui::context_menu) focus_handle: FocusHandle,
    /// Whoever was focused before the menu: the action is dispatched to it, and shortcuts are
    /// looked up from it.
    pub(in crate::ui::context_menu) previous_focus: Option<FocusHandle>,
}
