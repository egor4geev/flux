use flux_flow::NodeId;
use gpui::{Pixels, Point};

use crate::flows::view::geometry::Pt;

/// Active node card drag state (live world preview without writing JSON until mouse-up).
#[derive(Debug, Clone)]
pub(in crate::flows::ui) struct NodeDrag {
    pub node_id: NodeId,
    pub start_window: Point<Pixels>,
    pub orig_pos: Pt,
    pub current_pos: Pt,
    pub moved: bool,
    /// The other selected blocks moving along, with their positions at the start.
    pub companions: Vec<(NodeId, Pt)>,
}
