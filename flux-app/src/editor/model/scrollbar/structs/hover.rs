use gpui::Pixels;

use crate::editor::model::scrollbar::HoverItem;

// --- The marks' tooltip ---

/// The marks under the mouse: what the tooltip says, and where.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) struct Hover {
    /// The middle of the marks, and the lane's left edge (window coordinates).
    pub(in crate::editor) y: Pixels,
    pub(in crate::editor) left: Pixels,
    pub(in crate::editor) items: Vec<HoverItem>,
    /// More problems than the tooltip lists.
    pub(in crate::editor) more: usize,
}
