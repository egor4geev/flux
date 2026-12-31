use std::collections::{HashMap, HashSet};

use flux_dap::{DebugThread, FrameId, StackFrame, ThreadId};

/// The threads and their calls, as they stood.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stack {
    pub(crate) threads: Vec<DebugThread>,
    /// What has been read of them.
    pub(crate) calls: HashMap<ThreadId, Vec<StackFrame>>,
    /// The threads with more calls than were read.
    pub(crate) more: HashSet<ThreadId>,
    /// The thread and the call in front.
    pub(crate) thread: Option<ThreadId>,
    pub(crate) frame: Option<FrameId>,
}
