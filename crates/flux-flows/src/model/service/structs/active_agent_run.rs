use std::sync::mpsc::Sender;

use flux_flow::{AgentRunResult, FlowId, NodeId};
use gpui::{Entity, Subscription};

use flux_agents::session::ClaudeSession;

pub(in crate::model::service) struct ActiveAgentRun {
    pub(in crate::model::service) flow_id: FlowId,
    pub(in crate::model::service) node_id: NodeId,
    pub(in crate::model::service) agent_id: String,
    /// A private step (API 0.9): its session is never kept for «Chat ↗» or reuse.
    pub(in crate::model::service) private: bool,
    pub(in crate::model::service) session: Entity<ClaudeSession>,
    pub(in crate::model::service) branches: Vec<String>,
    pub(in crate::model::service) max_turns: u32,
    pub(in crate::model::service) last_activity: Option<(bool, String, Option<String>)>,
    pub(in crate::model::service) reply: Option<Sender<Result<AgentRunResult, String>>>,
    pub(in crate::model::service) _sub: Subscription,
}
