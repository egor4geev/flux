use gpui::Pixels;

use crate::editor::ui::scrollbar::HoverItem;

// --- The marks' tooltip ---

/// The marks under the mouse: what the tooltip says, and where.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor::ui::scrollbar) struct Hover {
    /// The middle of the marks, and the lane's left edge (window coordinates).
    pub(in crate::editor::ui::scrollbar) y: Pixels,
    pub(in crate::editor::ui::scrollbar) left: Pixels,
    pub(in crate::editor::ui::scrollbar) items: Vec<HoverItem>,
    /// More problems than the tooltip lists.
    pub(in crate::editor::ui::scrollbar) more: usize,
}
