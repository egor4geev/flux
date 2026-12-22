use flux_agent::session::AgentSender;

/// The prompt for the backend and the attribution for the visible entry.
/// These travel together even while history or a region check is pending.
pub(in crate::model::session) struct AgentPrompt {
    pub(in crate::model::session) text: String,
    pub(in crate::model::session) sender: Option<AgentSender>,
}
