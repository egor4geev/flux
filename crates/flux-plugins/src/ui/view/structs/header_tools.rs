use gpui::AnyElement;

/// What the plugin's first toolbar puts in the header of its window (API 0.12).
#[derive(Default)]
pub(crate) struct HeaderTools {
    /// Before the title: the way back.
    pub(crate) before: Vec<AnyElement>,
    /// Right after the title: its menus — an account, a period.
    pub(crate) beside: Vec<AnyElement>,
    /// At the end, before the window's own button.
    pub(crate) after: Vec<AnyElement>,
}
