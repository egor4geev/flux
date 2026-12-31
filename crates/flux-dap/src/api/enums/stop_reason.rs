/// Why a thread stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    Breakpoint,
    Step,
    /// The user asked it to.
    Pause,
    Exception,
    /// The program begins.
    Entry,
    /// Another thread has stopped, and this one with it.
    WithOthers,
    /// The adapter's own word.
    Other(String),
}
