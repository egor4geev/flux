use super::debug_error::DebugError;
use super::start_step::StartStep;

/// How a session is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum DebugStatus {
    Starting(StartStep),
    Running,
    /// A thread stands: the session's threads say which and why.
    Paused,
    /// The program is over; its code, when the adapter says it.
    Ended {
        code: Option<i32>,
    },
    Failed(DebugError),
}
