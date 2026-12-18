#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Running,
    /// Waiting for the user: a permission prompt, a question, the plan.
    RequiresAction,
}
