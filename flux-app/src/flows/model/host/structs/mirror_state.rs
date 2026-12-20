use std::collections::HashMap;
use std::time::Instant;

use flux_agent::{AgentId, RateLimits};
use flux_flow::RegionVerdict;

use crate::flows::model::host::AgentMirror;

#[derive(Default)]
pub(in crate::flows) struct MirrorState {
    pub(in crate::flows::model::host) agents: HashMap<String, AgentMirror>,
    pub(in crate::flows::model::host) default_agent: Option<AgentId>,
    pub(in crate::flows) limits: HashMap<String, (Instant, RateLimits)>,
    pub(in crate::flows::model::host) regions: HashMap<String, RegionVerdict>,
    pub(in crate::flows) tool_writes: HashMap<(String, String), bool>,
}
