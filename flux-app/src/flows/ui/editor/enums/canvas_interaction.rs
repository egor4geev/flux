use crate::flows::ui::editor::{CatalogDrag, NodeDrag, PanDrag, WireDraw};
use crate::flows::view::groups;

/// Active single-gesture interaction on the canvas / overlays (guarantees zero drag conflicts).
pub(in crate::flows::ui) enum CanvasInteraction {
    Pan(PanDrag),
    NodeDrag(NodeDrag),
    WireDraw(WireDraw),
    CatalogDrag(CatalogDrag),
    ZoneDrag(groups::ZoneDrag),
    ZoneResize(groups::ZoneResize),
    Marquee(groups::Marquee),
}
