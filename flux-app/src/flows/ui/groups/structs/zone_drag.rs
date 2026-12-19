use flux_flow::NodeId;
use gpui::{Pixels, Point};

use crate::flows::view::geometry::Pt;

/// A group dragged by its title strip, with the blocks that were inside it when it started.
#[derive(Debug, Clone)]
pub(crate) struct ZoneDrag {
    pub zone_id: String,
    pub start_window: Point<Pixels>,
    pub delta: Pt,
    pub members: Vec<NodeId>,
    pub moved: bool,
}
