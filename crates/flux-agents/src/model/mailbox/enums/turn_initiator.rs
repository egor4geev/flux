/// Who initiated the active or most recent turn of a session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TurnInitiator {
    /// Human user writing directly in the chat.
    #[default]
    User,
    /// Parent agent sending a task or follow-up to this subagent.
    Parent { parent_session_id: String },
    /// Subagent automatically replying back to this parent agent.
    SubagentReply { child_session_id: String },
}
