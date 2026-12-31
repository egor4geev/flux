use gpui::EntityId;

/// Who started a run or a debugging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StartedBy {
    #[default]
    Person,
    /// The agent of this session.
    Agent(EntityId),
}
