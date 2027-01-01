use crate::api::*;
use futures::channel::oneshot::Sender;
use std::path::PathBuf;
pub(in crate::services::session) enum Request {
    Initialize,
    Launch,
    Configure,
    Exceptions,
    Points(PathBuf, Vec<Breakpoint>),
    Threads,
    Stack(ThreadId, usize),
    /// The last field of these two: who gets the answer instead of the session's events.
    Scopes(FrameId, Option<Sender<DebugEvent>>),
    Variables(
        VariablesRef,
        Option<(usize, usize)>,
        Option<Sender<DebugEvent>>,
    ),
    Evaluate(u64, Option<FrameId>),
    Exception(ThreadId),
    Resume(i64, u64),
    Pause,
    Terminate,
    Disconnect,
}
