use super::stop::Stop;
use super::thread_id::ThreadId;

/// A thread of the program, or of a process it has started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugThread {
    pub id: ThreadId,
    pub name: String,
    /// The process, when there are several.
    pub process: Option<String>,
    /// Where it stands and why; none — it runs.
    pub stop: Option<Stop>,
}
