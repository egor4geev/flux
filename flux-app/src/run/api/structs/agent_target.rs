use gpui::EntityId;

/// Where a failed test would go: the window knows the chats, the panel shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AgentTarget {
    /// The chat that takes it: its session and its title; none — there is no chat, a new one does.
    pub(crate) chat: Option<(EntityId, String)>,
    /// Why that chat can't.
    pub(crate) chat_refuses: Option<String>,
    /// Why a new one can't.
    pub(crate) new_refuses: Option<String>,
}
