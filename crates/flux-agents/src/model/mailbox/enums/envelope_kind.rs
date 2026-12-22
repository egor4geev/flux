/// Semantic role of a message delivered through an agent's mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeKind {
    /// Initial task delegated from a parent agent to a subagent.
    ParentTask,
    /// Follow-up instruction sent from a parent agent to an existing subagent.
    ParentFollowUp,
    /// Automatic reply routed from a subagent back to its parent when a parent-initiated turn ends.
    SubagentReply,
}
