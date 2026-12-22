use gpui::Pixels;

use crate::model::scrollbar::HoverItem;

// --- The marks' tooltip ---

/// The marks under the mouse: what the tooltip says, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct Hover {
    /// The middle of the marks, and the lane's left edge (window coordinates).
    pub(crate) y: Pixels,
    pub(crate) left: Pixels,
    pub(crate) items: Vec<HoverItem>,
    /// More problems than the tooltip lists.
    pub(crate) more: usize,
}
