//! What the message field asks of its chat.

/// While the agent waits for the user, the message field answers it (release 0.10.0): a message is
/// what to do instead, what to change in the plan, or an answer of the user's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerEvent {
    /// The message sent answers the agent's question `id`.
    Reply { id: String, text: String },
    /// ⌘↵ in the empty field: the recommended answer.
    TakeRecommended,
    /// Esc in the empty field over a permission: it is declined.
    Decline,
    /// The user no longer writes an answer of their own: the buttons take the keys back.
    DropReply,
}
