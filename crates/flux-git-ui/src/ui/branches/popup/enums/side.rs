/// Where a branch's submenu opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::branches::popup) enum Side {
    /// To the right of the popup, level with the branch.
    Right,
    /// In the popup's place, with a way back: the window has no room beside the popup.
    Over,
}
