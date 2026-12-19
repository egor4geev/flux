use std::cell::Cell;

use gpui::{Bounds, Pixels};

/// The open submenu of a branch row.
/// Where the popup and its submenu were drawn (window coordinates), for the submenu's side: to the
/// right of the popup when the window has room for it there, else over the popup's right part —
/// the popup itself never moves for it (the window's edge would push the two along).
#[derive(Default)]
pub(in crate::git::ui::branches::popup) struct SubmenuPlacement {
    pub(in crate::git::ui::branches::popup) popup: Cell<Option<Bounds<Pixels>>>,
    /// The submenu's width as laid out, and its row.
    pub(in crate::git::ui::branches::popup) submenu: Cell<Option<(usize, Pixels)>>,
}
