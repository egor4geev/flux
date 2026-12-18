use std::collections::BTreeMap;

use crate::agents::model::store::CachedAgent;

// --- Persistent probe & limits cache (`agent-probe-cache.json`) ---

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(in crate::agents::model::store) struct ProbeCache {
    #[serde(default)]
    pub(in crate::agents::model::store) agents: BTreeMap<String, CachedAgent>,
}
