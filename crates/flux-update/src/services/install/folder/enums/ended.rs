use std::time::Duration;

/// How the previous Flux was gone, and after how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    /// It exited by itself.
    Exited(Duration),
    /// It still ran after the wait and was ended.
    Terminated(Duration),
    /// It still runs: it couldn't be ended, or isn't gone after [`ENDING`].
    Running(Duration),
}
