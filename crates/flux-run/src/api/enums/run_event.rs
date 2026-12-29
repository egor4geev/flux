use super::run_state::RunState;

/// Events emitted by a running process handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunEvent {
    StateChanged(RunState),
    OutputLine(String),
    Exited(Option<i32>),
}
