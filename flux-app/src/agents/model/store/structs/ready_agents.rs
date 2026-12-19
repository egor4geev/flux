use std::collections::HashSet;

/// The agents whose CLI the last probe of any window found ready (installed and signed in).
#[derive(Default)]
pub(crate) struct ReadyAgents(pub(in crate::agents::model::store) HashSet<String>);
