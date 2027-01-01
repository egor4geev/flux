use gpui::EntityId;

/// The agent that started what is debugged, for the panel over it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgentDriver {
    /// Its session.
    pub(crate) chat: EntityId,
    /// The title of its chat.
    pub(crate) title: String,
    /// The user drives the program now, and the agent waits.
    pub(crate) taken: bool,
}
