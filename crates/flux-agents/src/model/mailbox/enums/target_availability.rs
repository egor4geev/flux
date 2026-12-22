/// Pure readiness snapshot of a target session used by [`MailboxBook`](crate::model::mailbox::MailboxBook).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetAvailability {
    /// Live session in memory and idle: ready to accept a mailbox envelope immediately.
    ReadyNow,
    /// Live session currently busy (working, waiting for user, restarting, or waiting on region check).
    Busy,
    /// Live session whose saved transcript is still on disk and must load before sending.
    NeedsLoad,
    /// Session is unloaded in history and must be quietly resumed before delivery.
    NeedsResume,
    /// Target session cannot receive messages (missing, archived, deleted, or agent unavailable).
    Unavailable(String),
}
