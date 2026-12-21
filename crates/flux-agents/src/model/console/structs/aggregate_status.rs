/// Bubbled status and counts for a folder, folder history section, or parent's subagents.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct AggregateStatus {
    pub(crate) any_working: bool,
    pub(crate) any_waiting_permission: bool,
    pub(crate) any_waiting_question: bool,
    pub(crate) any_unseen: bool,
    pub(crate) active_count: usize,
    pub(crate) history_count: usize,
    pub(crate) subagent_count: usize,
}
