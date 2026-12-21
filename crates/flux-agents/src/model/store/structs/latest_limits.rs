use std::collections::HashMap;
use std::time::Instant;

use flux_agent::{AgentId, RateLimits};

/// Subscription limits per agent, and when they arrived: one global map across all windows.
#[derive(Default)]
pub struct LatestLimits(pub(in crate::model::store) HashMap<AgentId, (Instant, RateLimits)>);
