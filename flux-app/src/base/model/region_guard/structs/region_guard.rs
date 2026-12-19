use std::collections::HashMap;

use flux_agent::AgentId;
use flux_agent::region::RouteKey;
use gpui::Task;

use crate::base::model::region_guard::{AgentGuardState, RouteState};

pub struct RegionGuard {
    pub(in crate::base::model::region_guard) agents: HashMap<AgentId, AgentGuardState>,
    pub(in crate::base::model::region_guard) routes: HashMap<RouteKey, RouteState>,
    pub(in crate::base::model::region_guard) _network: Option<Task<()>>,
}
