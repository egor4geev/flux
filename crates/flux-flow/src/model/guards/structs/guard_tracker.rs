use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::guards::TargetGuardState;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardTracker {
    /// Keyed by `"{flow_id}\0{context_key}"` so JSON serialization stays flat and clean.
    pub(in crate::model::guards) targets: BTreeMap<String, TargetGuardState>,
}
