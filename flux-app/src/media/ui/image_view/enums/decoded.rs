use std::sync::Arc;

use gpui::RenderImage;
use resvg::usvg;

pub(in crate::media::ui::image_view) enum Decoded {
    /// The picture (shrunk to fit the size asked for) and its own size.
    Raster(Arc<RenderImage>, u32, u32),
    Svg(Arc<usvg::Tree>),
}
