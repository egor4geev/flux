use std::collections::BTreeMap;

use crate::model::store::CachedAgent;

// --- Persistent probe & limits cache (`agent-probe-cache.json`) ---

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct ProbeCache {
    #[serde(default)]
    pub(crate) agents: BTreeMap<String, CachedAgent>,
}
