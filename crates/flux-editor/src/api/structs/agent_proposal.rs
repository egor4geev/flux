use flux_agent::Answer;
use gpui::{App, EntityId, Subscription};

/// Deliver a decision to the originating session, preserving its request identifier.
pub type ProposalReply = Box<dyn Fn(&str, Answer, &mut App)>;

/// A pending edit shown in a diff tab. Dropping the tab stops listening for withdrawal.
pub struct AgentProposal {
    pub session: EntityId,
    pub agent_id: String,
    pub request: String,
    pub reply: ProposalReply,
    pub withdrawal: Subscription,
}
