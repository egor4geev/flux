use std::time::Instant;

use crate::media::ui::image_view::Zoom;

/// A zoom step on its way (⌘= / ⌘−, 1:1, Fit — keys, buttons, the menu): the scale glides from
/// `from` to `to` ([`motion::SMOOTH`]), the point of the picture in the middle of the view staying
/// there. The wheel and the trackpad zoom by hand, at once: they don't glide.
///
/// [`motion::SMOOTH`]: crate::base::motion::SMOOTH
pub(in crate::media::ui::image_view) struct ZoomGlide {
    pub(in crate::media::ui::image_view) from: f32,
    pub(in crate::media::ui::image_view) to: f32,
    /// The zoom once the glide has ended (Fit stays Fit as the tab is resized).
    pub(in crate::media::ui::image_view) target: Zoom,
    pub(in crate::media::ui::image_view) since: Instant,
    /// The point in the middle of the view, as [`ImageView::middle`] has it.
    ///
    /// [`ImageView::middle`]: crate::media::image_view::ImageView::middle
    pub(in crate::media::ui::image_view) middle: (f32, f32),
}
