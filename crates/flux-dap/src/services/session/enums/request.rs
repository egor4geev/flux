use crate::api::*;
use std::path::PathBuf;
pub(in crate::services::session) enum Request {
    Initialize,
    Launch,
    Configure,
    Exceptions,
    Points(PathBuf, Vec<Breakpoint>),
    Threads,
    Stack(ThreadId, usize),
    Scopes(FrameId),
    Variables(VariablesRef, Option<(usize, usize)>),
    Evaluate(u64, Option<FrameId>),
    Exception(ThreadId),
    Resume(i64, u64),
    Pause,
    Terminate,
    Disconnect,
}
