//! What a notice of the automation engine is about.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Paused,
    Resumed,
    ApprovalNeeded,
    DigestReady,
    RunFailed,
    KillSwitch,
}
