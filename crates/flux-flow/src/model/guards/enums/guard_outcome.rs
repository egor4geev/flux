use crate::model::guards::GuardReject;

/// Outcome of evaluating a `Guard` node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardOutcome {
    Pass,
    Skip(GuardReject),
    QuietHours { ends_at_unix: u64 },
}
