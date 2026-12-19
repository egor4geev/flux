use std::time::Instant;

use gpui::Pixels;

/// What a [`Glide`](crate::base::ui::notifications::structs::glide::Glide) keeps between frames.
pub(in crate::base::ui::notifications) struct GlideState {
    /// The card's distance from the window's bottom edge in the last frame.
    pub(in crate::base::ui::notifications) rise: Pixels,
    /// The shift it glides away from (down is positive), and since when.
    pub(in crate::base::ui::notifications) from: f32,
    pub(in crate::base::ui::notifications) since: Instant,
}
