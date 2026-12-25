use std::cell::Cell;

use gpui::{Bounds, Pixels, Size};

/// Where the popup, its rows and its submenu were drawn (window coordinates): the submenu is level
/// with its row and stays within the window. The popup itself never moves for it.
#[derive(Default)]
pub(in crate::ui::branches::popup) struct SubmenuPlacement {
    pub(in crate::ui::branches::popup) popup: Cell<Option<Bounds<Pixels>>>,
    pub(in crate::ui::branches::popup) list: Cell<Option<Bounds<Pixels>>>,
    /// The submenu's size as laid out, and its row.
    pub(in crate::ui::branches::popup) submenu: Cell<Option<(usize, Size<Pixels>)>>,
}
