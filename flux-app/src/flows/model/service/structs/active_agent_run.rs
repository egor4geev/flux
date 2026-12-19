use std::sync::mpsc::Sender;

use flux_flow::{AgentRunResult, FlowId, NodeId};
use gpui::{Entity, Subscription};

use crate::agents::session::ClaudeSession;

pub(in crate::flows::model::service) struct ActiveAgentRun {
    pub(in crate::flows::model::service) flow_id: FlowId,
    pub(in crate::flows::model::service) node_id: NodeId,
    pub(in crate::flows::model::service) agent_id: String,
    /// A private step (API 0.9): its session is never kept for «Chat ↗» or reuse.
    pub(in crate::flows::model::service) private: bool,
    pub(in crate::flows::model::service) session: Entity<ClaudeSession>,
    pub(in crate::flows::model::service) branches: Vec<String>,
    pub(in crate::flows::model::service) max_turns: u32,
    pub(in crate::flows::model::service) last_activity: Option<(bool, String, Option<String>)>,
    pub(in crate::flows::model::service) reply: Option<Sender<Result<AgentRunResult, String>>>,
    pub(in crate::flows::model::service) _sub: Subscription,
}
