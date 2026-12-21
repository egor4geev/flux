use std::collections::HashMap;
use std::time::Instant;

use flux_agent::{AgentId, RateLimits};
use flux_flow::RegionVerdict;

use crate::model::host::AgentMirror;

#[derive(Default)]
pub(crate) struct MirrorState {
    pub(in crate::model::host) agents: HashMap<String, AgentMirror>,
    pub(in crate::model::host) default_agent: Option<AgentId>,
    pub(crate) limits: HashMap<String, (Instant, RateLimits)>,
    pub(in crate::model::host) regions: HashMap<String, RegionVerdict>,
    pub(crate) tool_writes: HashMap<(String, String), bool>,
}
