#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlanceState {
    Starting,
    Working,
    Waiting,
    Idle,
    /// The process ended on its own (exit code 0) or was stopped.
    Stopped,
    /// The process ended with an error.
    Failed,
}
