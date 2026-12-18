use flux_agent::AgentId;

#[derive(Debug, Clone)]
pub(in crate::model::engine) struct TrackedSession {
    pub(in crate::model::engine) agent_id: AgentId,
    pub(in crate::model::engine) session_id: String,
    pub(in crate::model::engine) last_used_unix: u64,
    pub(in crate::model::engine) live: bool,
    pub(in crate::model::engine) resumable: bool,
    /// Monotonic taint flag: once foreign text entered this session, any future run resuming it
    /// inherits the taint.
    pub(in crate::model::engine) tainted: bool,
}
