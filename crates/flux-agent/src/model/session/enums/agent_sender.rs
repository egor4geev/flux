/// The sender of a mailbox message, as named when it was sent.
/// Only the mailbox supplies this metadata, never text typed by the user.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AgentSender {
    Parent(String),
    Subagent(String),
}
