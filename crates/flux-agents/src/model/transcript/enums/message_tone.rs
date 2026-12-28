/// Visual speaker role of a `UserEntry` rendered in the conversation transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageTone {
    /// The human user's own message.
    User,
    /// An incoming reply delivered from a subagent (live or restored from history).
    SubagentReply,
    /// A task or follow-up sent by a parent agent to this subagent session.
    ParentTask,
}
