/// Reason a guard rejected or skipped an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardReject {
    SelfEcho,
    DuplicateEvent,
    TargetDenied(String),
    TargetNotAllowed(String),
    CooldownActive { remaining_secs: u64 },
    MaxStreakReached { streak: u32, limit: u32 },
    ConditionNotMet,
}
