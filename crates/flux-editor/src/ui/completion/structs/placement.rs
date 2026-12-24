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
    pub(in crate::ui::completion) width: Pixels,
    /// Rows shown at once.
    pub(in crate::ui::completion) rows: usize,
    /// The height limit of the selected item's documentation; `None` — no room for it.
    pub(in crate::ui::completion) docs_height: Option<Pixels>,
    /// The word's edge by the menu: what the menu grows out of and shrinks back into.
    pub(in crate::ui::completion) anchor: Point<Pixels>,
}
