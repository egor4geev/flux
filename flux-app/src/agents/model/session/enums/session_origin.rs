use crate::agents::model::session::FlowSessionPolicy;

/// Who owns this [`ClaudeSession`](crate::agents::session::ClaudeSession): an interactive user tab or an automated `flux-flow` run.
#[derive(Clone, Debug, Default)]
pub(crate) enum SessionOrigin {
    #[default]
    User,
    Flow(FlowSessionPolicy),
}
