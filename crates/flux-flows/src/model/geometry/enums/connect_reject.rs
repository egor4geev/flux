/// Reason a proposed wire connection was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectReject {
    MissingNode,
    SelfLoop,
    TargetIsTrigger,
    DuplicateEdge,
    CycleDetected,
}
