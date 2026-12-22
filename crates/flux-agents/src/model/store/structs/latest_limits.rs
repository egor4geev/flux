use std::collections::HashMap;

use flux_agent::AgentId;

use crate::model::store::CachedLimits;

/// Subscription limits per agent, and when they arrived: one global map across all windows.
#[derive(Default)]
pub struct LatestLimits(pub(in crate::model::store) HashMap<AgentId, CachedLimits>);
