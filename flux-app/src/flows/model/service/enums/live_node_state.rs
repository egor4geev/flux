/// Per-node live execution state shown as badges and rings on the visual canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LiveNodeState {
    Running,
    Done { duration_ms: u64 },
    WaitingApproval,
    Paused,
    Rejected,
    Failed,
}
