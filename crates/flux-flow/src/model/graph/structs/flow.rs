use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::{Edge, FlowScope, Zone};
use crate::model::graph::{FlowId, Node, default_schema_version};

/// Complete declarative definition of a single automation workflow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: FlowId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub enabled: bool,
    /// Explicit confirmation recorded when the user enabled full-autonomy nodes on this flow.
    #[serde(default)]
    pub full_autonomy_confirmed: bool,
    /// SHA-256 fingerprint of security-relevant node settings when `full_autonomy_confirmed` was
    /// granted. Any later edit to sandbox/push/approval/target fields invalidates confirmation.
    #[serde(default)]
    pub full_autonomy_hash: Option<String>,
    #[serde(default)]
    pub scope: FlowScope,
    /// Bound to a private target (plugin API 0.9, a FluxGram hidden chat): every run of the flow
    /// is private. Set by the Automations window when such a target is bound.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// The bound target ids that came from a private target (plugin API 0.9): `private` is set
    /// while any of them is still bound ([`Flow::sync_private_targets`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub private_targets: Vec<String>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
    /// Unknown top-level fields preserved across Flux downgrades/upgrades.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}
