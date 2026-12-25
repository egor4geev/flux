use gpui::Action;

/// An item of a branch's submenu.
pub(crate) struct SubItem {
    pub label: String,
    /// The label with the whole names, when some are cut in it.
    pub whole: Option<String>,
    pub action: Box<dyn Action>,
    /// It takes something away: shown in the color of an error.
    pub danger: bool,
}
