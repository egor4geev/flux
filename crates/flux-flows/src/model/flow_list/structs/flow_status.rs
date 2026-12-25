use crate::model::flow_list::StatusTone;

/// The last line of a flow's row: what it waits for, or how its last run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlowStatus {
    pub text: String,
    pub tone: StatusTone,
}
