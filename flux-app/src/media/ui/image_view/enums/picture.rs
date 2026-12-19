use std::sync::Arc;

use gpui::{RenderImage, Task};
use resvg::usvg;

/// A decoded picture.
pub(in crate::media::ui::image_view) enum Picture {
    Raster {
        /// The picture for the screen: no larger than the largest display (a larger one is shrunk
        /// to fit it), what Fit and smaller zooms show (`display_size`). An animation keeps its
        /// own size.
        image: Arc<RenderImage>,
        /// The picture's own size.
        width: u32,
        height: u32,
        /// The picture at its own size, while the zoom shows it larger than `image` (toward 1:1):
        /// decoded in the background (`image`, scaled, shows meanwhile), dropped on zooming out
        /// and when the view is out of sight.
        full: Option<Arc<RenderImage>>,
        loading_full: Option<Task<()>>,
    },
    Svg {
        tree: Arc<usvg::Tree>,
        /// The drawing at the scale it was drawn for, in device pixels per SVG unit.
        raster: Option<(f32, Arc<RenderImage>)>,
        /// A drawing at another scale on its way.
        drawing: Option<(f32, Task<()>)>,
    },
}
