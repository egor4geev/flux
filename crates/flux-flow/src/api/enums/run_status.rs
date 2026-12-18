use serde::{Deserialize, Serialize};

/// Terminal or intermediate status of a flow run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    WaitingApproval,
    Paused,
    Completed,
    Skipped,
    Rejected,
    Cancelled,
    Failed,
}
