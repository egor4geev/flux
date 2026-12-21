/// Lifecycle state of an agent session inspected by the commit window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentSessionState {
    /// Still loading its saved history; don't prune files yet.
    Loading,
    /// Has a running process; edits may not be in git's status yet.
    Started,
    /// Restored or stopped without a process; files already committed can be pruned.
    Stopped,
}
