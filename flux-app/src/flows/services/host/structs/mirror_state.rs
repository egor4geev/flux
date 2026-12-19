use std::collections::HashMap;
use std::time::Instant;

use flux_agent::{AgentId, RateLimits};
use flux_flow::RegionVerdict;

use crate::flows::services::host::AgentMirror;

#[derive(Default)]
pub(in crate::flows::services::host) struct MirrorState {
    pub(in crate::flows::services::host) agents: HashMap<String, AgentMirror>,
    pub(in crate::flows::services::host) default_agent: Option<AgentId>,
    pub(in crate::flows::services::host) limits: HashMap<String, (Instant, RateLimits)>,
    pub(in crate::flows::services::host) regions: HashMap<String, RegionVerdict>,
    pub(in crate::flows::services::host) tool_writes: HashMap<(String, String), bool>,
}
