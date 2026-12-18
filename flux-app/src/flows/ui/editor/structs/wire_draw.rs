use flux_flow::NodeId;
use gpui::Hsla;

use crate::flows::view::geometry::{ConnectReject, Pt};

/// Active wire creation gesture dragged from an output port.
#[derive(Debug, Clone)]
pub(in crate::flows::ui) struct WireDraw {
    pub from_node: NodeId,
    pub from_port: String,
    pub from_color: Hsla,
    pub start_world: Pt,
    pub cursor_world: Pt,
    pub snap_target: Option<NodeId>,
    pub invalid_target: Option<(NodeId, ConnectReject)>,
}
