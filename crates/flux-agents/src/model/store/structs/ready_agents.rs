use std::collections::HashSet;

/// The agents whose CLI the last probe of any window found ready (installed and signed in).
#[derive(Default)]
pub struct ReadyAgents(pub(in crate::model::store) HashSet<String>);
