use flux_flow::EdgeId;
use gpui::Hsla;

use crate::view::geometry::WireCubic;

/// A wire ready to draw, in screen pixels.
#[derive(Clone)]
pub(in crate::ui::canvas) struct PaintedWire {
    pub(in crate::ui::canvas) edge_id: EdgeId,
    pub(in crate::ui::canvas) cubic: WireCubic,
    pub(in crate::ui::canvas) color: Hsla,
    pub(in crate::ui::canvas) width: f32,
    pub(in crate::ui::canvas) label: Option<String>,
    /// The run is passing it now: moving dashes.
    pub(in crate::ui::canvas) running: bool,
    pub(in crate::ui::canvas) hovered: bool,
}
