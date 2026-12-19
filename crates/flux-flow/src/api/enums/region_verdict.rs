use serde::{Deserialize, Serialize};

/// Region check verdict for an agent (mirrors `RegionGuard::verdict_for` in `flux-app`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RegionVerdict {
    /// Check is off or the route's country is allowed for this agent.
    Allowed,
    /// Country check is in flight.
    Checking,
    /// Agent is blocked in this country (or country could not be determined).
    Blocked { country: Option<String> },
}
