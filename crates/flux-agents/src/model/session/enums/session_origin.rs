use crate::model::session::{FlowSessionPolicy, SubagentPolicy};

/// Who owns this [`AgentSession`](crate::session::AgentSession): an interactive user tab,
/// an automated `flux-flow` run, or a level-2 subagent spawned by a parent session.
#[derive(Clone, Debug, Default)]
pub(crate) enum SessionOrigin {
    #[default]
    User,
    Flow(FlowSessionPolicy),
    Subagent(SubagentPolicy),
}
