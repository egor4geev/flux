use std::cell::Cell;

use gpui::{Pixels, Point};

/// Where the tabs were drawn last, relative to the tab bar, so the underline can glide from one to
/// the other: the labels' widths depend on the language, so they are measured, not counted. A tab
/// that moved asks for one more frame, and the underline follows (as `ui::Segments`' pill does).
#[derive(Default)]
pub(in crate::git::ui::commit::panel) struct TabPlaces {
    /// The bar's padding box in the window, this frame (measured before its tabs).
    pub(in crate::git::ui::commit::panel) origin: Cell<Point<Pixels>>,
    /// Each tab's left edge in the bar and its width: Commit, Stash.
    pub(in crate::git::ui::commit::panel) places: Cell<[Option<(f32, f32)>; 2]>,
}
