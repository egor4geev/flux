use serde::{Deserialize, Serialize};

/// Stable identifier of a workflow (`"autopilot"`, `"telegram-responder"`, …).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FlowId(pub String);
