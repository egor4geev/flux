use std::time::Instant;

use gpui::Pixels;

/// What a [`Glide`](crate::ui::notifications::structs::glide::Glide) keeps between frames.
pub(in crate::ui::notifications) struct GlideState {
    /// The card's distance from the window's bottom edge in the last frame.
    pub(in crate::ui::notifications) rise: Pixels,
    /// The shift it glides away from (down is positive), and since when.
    pub(in crate::ui::notifications) from: f32,
    pub(in crate::ui::notifications) since: Instant,
}
