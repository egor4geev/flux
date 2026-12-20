use flux_flow::NodeId;

use crate::flows::model::geometry::Pt;

/// A ⇧-drag marquee on the empty canvas (canvas-local screen points): `base` is the selection it
/// adds to, `hits` the blocks it touches now.
#[derive(Debug, Clone)]
pub(crate) struct Marquee {
    pub start: Pt,
    pub current: Pt,
    pub base: Vec<NodeId>,
    pub hits: Vec<NodeId>,
}
