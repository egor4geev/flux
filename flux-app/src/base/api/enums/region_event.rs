//! What the country check tells its subscribers (`base::region_guard`).

use flux_agent::AgentId;

use crate::base::region_guard::Refusal;

/// What the guard tells subscribers.
#[derive(Debug, Clone, PartialEq)]
pub enum RegionEvent {
    /// Some agent's verdict changed in a way that shows: the flag, the banners.
    Changed,
    /// `agent_id` became blocked: its sessions kill their processes.
    Blocked { agent_id: AgentId, refusal: Refusal },
    /// `agent_id` is allowed again after a block.
    Unblocked { agent_id: AgentId },
}
