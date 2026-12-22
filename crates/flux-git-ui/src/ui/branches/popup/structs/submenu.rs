use crate::model::branches::popup::SubItem;

pub(in crate::ui::branches::popup) struct Submenu {
    /// The row it belongs to.
    pub(in crate::ui::branches::popup) row: usize,
    pub(in crate::ui::branches::popup) items: Vec<Option<SubItem>>,
    /// The item chosen with the keys.
    pub(in crate::ui::branches::popup) selected: Option<usize>,
}
