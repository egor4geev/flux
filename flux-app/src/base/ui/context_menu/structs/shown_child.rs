use gpui::{Pixels, Point};

/// A submenu as it was drawn — its item, its row selected with the keyboard, its place and the
/// point it grew out of: what its exit draws once it has closed.
#[derive(Clone, Copy)]
pub(in crate::base::ui::context_menu) struct ShownChild {
    pub(in crate::base::ui::context_menu) index: usize,
    pub(in crate::base::ui::context_menu) selected: Option<usize>,
    pub(in crate::base::ui::context_menu) origin: Point<Pixels>,
    pub(in crate::base::ui::context_menu) anchor: Point<Pixels>,
}
