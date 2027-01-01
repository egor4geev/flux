use super::run_error::RunError;

/// Lifecycle state of an active run session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RunState {
    #[default]
    Idle,
    Building,
    Running,
    Exited {
        code: Option<i32>,
    },
    /// It didn't start.
    Failed {
        error: RunError,
    },
}
