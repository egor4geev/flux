use flux_flow::{Flow, FlowId, ProjectGroup};

/// Serialized FIFO flow-graph mutations executed by a single background worker so rapid edits
/// (e.g. Inspector commit + canvas drag or repeated Undo) never race on disk or clobber snapshots.
pub(in crate::flows::model::service) enum FlowMutation {
    Save(Box<Flow>),
    Delete(FlowId),
    SetEnabled(FlowId, bool),
    SetProjectGroups(Vec<ProjectGroup>),
}
