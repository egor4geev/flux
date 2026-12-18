use flux_flow::EdgeId;
use gpui::Hsla;

use crate::flows::view::geometry::WireCubic;

/// Precomputed wire geometry used by both the paint canvas and wire label pills.
#[derive(Clone)]
pub(in crate::flows::ui::canvas) struct PaintedWire {
    pub(in crate::flows::ui::canvas) edge_id: EdgeId,
    pub(in crate::flows::ui::canvas) cubic: WireCubic,
    pub(in crate::flows::ui::canvas) from_color: Hsla,
    pub(in crate::flows::ui::canvas) to_color: Hsla,
    pub(in crate::flows::ui::canvas) label: Option<String>,
    pub(in crate::flows::ui::canvas) traced: bool,
    pub(in crate::flows::ui::canvas) hovered: bool,
}
