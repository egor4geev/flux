//! What a session is doing, as the plugin sees it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    /// The process is starting.
    Starting,
    /// Claude works on a turn.
    Working,
    /// A question waits for the user: a permission, Claude's questions, the plan.
    Waiting,
    /// Nothing runs: the user's turn.
    Idle,
    /// No process (the pult's unloaded session, or one whose process ended): a message resumes it.
    Unloaded,
}
