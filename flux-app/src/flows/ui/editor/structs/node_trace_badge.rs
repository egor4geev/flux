use crate::flows::service::LiveNodeState;

/// Visual trace badge attached to one node during live execution, Dry Run, or run inspection.
#[derive(Debug, Clone)]
pub(in crate::flows::ui) struct NodeTraceBadge {
    pub state: LiveNodeState,
    pub label: String,
}
