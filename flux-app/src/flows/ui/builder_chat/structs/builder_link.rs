use flux_flow::FlowId;

/// What the builder knows of its workflow, shared with the session's hidden context.
#[derive(Default)]
pub(in crate::flows::ui) struct BuilderLink {
    /// The workflow the chat builds: the edited one, or the one its first version created.
    pub flow_id: Option<FlowId>,
    /// The workflow's JSON as the agent last saw it (its system prompt, its last version, the
    /// last hidden context).
    pub agent_knows: Option<String>,
}
