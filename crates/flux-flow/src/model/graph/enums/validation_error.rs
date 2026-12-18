use crate::model::graph::{EdgeId, NodeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    EmptyFlowId,
    InvalidFlowId(String),
    EmptyNodeId,
    DuplicateNodeId(NodeId),
    EmptyEdgeId,
    DuplicateEdgeId(EdgeId),
    MissingEdgeEndpoint { edge: EdgeId, node: NodeId },
    SelfLoop { edge: EdgeId, node: NodeId },
    InvalidQuietHours { node: NodeId },
    CycleDetected,
}
