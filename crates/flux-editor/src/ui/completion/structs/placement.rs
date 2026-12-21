use gpui::{Pixels, Point};

use flux_base::popup::Side;

/// Where a menu is drawn: worked out from its word's place on screen each frame, kept for its
/// exit.
#[derive(Clone, Copy)]
pub(in crate::ui::completion) struct Placement {
    pub(in crate::ui::completion) side: Side,
    /// The window point of the corner on the word's side: the top left below the word, the bottom
    /// left above it.
    pub(in crate::ui::completion) position: Point<Pixels>,
    /// Rows shown at once.
    pub(in crate::ui::completion) rows: usize,
    /// The selected item's documentation, when it is drawn: on the left of the menu (true) or on
    /// its right; and its height limit.
    pub(in crate::ui::completion) docs_left: Option<bool>,
    pub(in crate::ui::completion) docs_height: Pixels,
    /// The word's edge by the menu: what the menu grows out of and shrinks back into.
    pub(in crate::ui::completion) anchor: Point<Pixels>,
}
