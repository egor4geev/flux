use crate::protocol::Incoming;

/// What the process sends the window.
#[derive(Debug, Clone, PartialEq)]
pub enum ProcessEvent {
    Frame(Box<Incoming>),
    /// The process is gone. `stderr` — its last lines (why it failed to start, a crash).
    Exited {
        code: Option<i32>,
        stderr: Vec<String>,
    },
}
