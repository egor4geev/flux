use flux_flow::NodeId;

use crate::model::issues::FlowIssueKind;

/// One thing to fix in a flow: in the block `node`, or in the flow as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlowIssue {
    pub node: Option<NodeId>,
    pub kind: FlowIssueKind,
}
