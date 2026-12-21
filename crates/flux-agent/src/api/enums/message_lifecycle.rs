/// Lifecycle state of a user message sent while a turn is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLifecycle {
    Queued,
    Started,
    Completed,
    Cancelled,
}
