use flux_flow::EdgeId;
use gpui::Hsla;

use crate::view::geometry::WireCubic;

/// Precomputed wire geometry used by both the paint canvas and wire label pills.
#[derive(Clone)]
pub(in crate::ui::canvas) struct PaintedWire {
    pub(in crate::ui::canvas) edge_id: EdgeId,
    pub(in crate::ui::canvas) cubic: WireCubic,
    pub(in crate::ui::canvas) from_color: Hsla,
    pub(in crate::ui::canvas) to_color: Hsla,
    pub(in crate::ui::canvas) label: Option<String>,
    pub(in crate::ui::canvas) traced: bool,
    pub(in crate::ui::canvas) hovered: bool,
}
