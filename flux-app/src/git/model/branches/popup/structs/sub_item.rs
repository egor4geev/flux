use gpui::Action;

/// An item of a branch's submenu.
pub(crate) struct SubItem {
    pub label: String,
    pub action: Box<dyn Action>,
}
