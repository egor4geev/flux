use gpui::ScrollHandle;

use crate::model::branches::popup::SubItem;

pub(in crate::ui::branches::popup) struct Submenu {
    /// The row it belongs to.
    pub(in crate::ui::branches::popup) row: usize,
    pub(in crate::ui::branches::popup) items: Vec<Option<SubItem>>,
    /// Follows the item chosen with the keys where the items don't fit.
    pub(in crate::ui::branches::popup) scroll: ScrollHandle,
    /// The item chosen with the keys.
    pub(in crate::ui::branches::popup) selected: Option<usize>,
}
