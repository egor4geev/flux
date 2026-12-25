use flux_flow::NodeId;

use crate::view::geometry::{ConnectReject, Pt};

/// Active wire creation gesture dragged from an output port.
#[derive(Debug, Clone)]
pub(in crate::ui) struct WireDraw {
    pub from_node: NodeId,
    pub from_port: String,
    pub start_world: Pt,
    pub cursor_world: Pt,
    pub snap_target: Option<NodeId>,
    pub invalid_target: Option<(NodeId, ConnectReject)>,
}
