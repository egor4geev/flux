use gpui::EntityId;

/// Who started a run or a debugging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StartedBy {
    #[default]
    Person,
    /// The agent of this session.
    #[allow(dead_code)] // B4: `run_tools.rs` and `debug_tools.rs` construct it.
    Agent(EntityId),
}
