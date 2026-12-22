use crate::model::graph::ValidationError;

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyFlowId => write!(f, "flow id cannot be empty"),
            Self::InvalidFlowId(id) => write!(f, "invalid flow id '{id}'"),
            Self::EmptyNodeId => write!(f, "node id cannot be empty"),
            Self::DuplicateNodeId(id) => write!(f, "duplicate node id '{id}'"),
            Self::EmptyEdgeId => write!(f, "edge id cannot be empty"),
            Self::DuplicateEdgeId(id) => write!(f, "duplicate edge id '{id}'"),
            Self::MissingEdgeEndpoint { edge, node } => {
                write!(f, "edge '{edge}' references unknown node '{node}'")
            }
            Self::SelfLoop { edge, node } => {
                write!(f, "edge '{edge}' forms a self-loop on node '{node}'")
            }
            Self::InvalidQuietHours { node } => {
                write!(
                    f,
                    "node '{node}' has out-of-range quiet hours (hour 0..=23, minute 0..=59)"
                )
            }
            Self::CycleDetected => write!(f, "flow graph contains a cycle"),
        }
    }
}
