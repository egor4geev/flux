use std::collections::HashMap;
use std::time::{Duration, Instant};

use flux_agent::{AgentId, RateLimits};
use flux_flow::RegionVerdict;

use crate::flows::services::host::{AgentMirror, FlowHostMirrors};

/// Limits older than this trigger a non-blocking background probe before starting an agent turn.
const LIMITS_STALE_AFTER: Duration = Duration::from_secs(5 * 60);

impl FlowHostMirrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_agents(
        &self,
        agents: HashMap<String, AgentMirror>,
        default_agent: Option<AgentId>,
    ) -> bool {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        let readiness_changed = state.default_agent != default_agent
            || state.agents.len() != agents.len()
            || agents.iter().any(|(id, next)| {
                state
                    .agents
                    .get(id)
                    .is_none_or(|prev| prev.enabled != next.enabled || prev.ready != next.ready)
            });
        state.agents = agents;
        state.default_agent = default_agent;
        readiness_changed
    }

    /// Updates cached limits. Returns `true` when any agent's utilization dropped or reset
    /// (worth waking paused flows).
    pub fn update_limits(&self, next: HashMap<String, (Instant, RateLimits)>) -> bool {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        let mut meaningfully_changed = false;
        for (id, (_, limits)) in &next {
            match state.limits.get(id) {
                None => meaningfully_changed = true,
                Some((_, prev)) => {
                    let prev_5h = prev
                        .five_hour
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    let next_5h = limits
                        .five_hour
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    let prev_7d = prev
                        .seven_day
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    let next_7d = limits
                        .seven_day
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    if prev_5h != next_5h || prev_7d != next_7d {
                        meaningfully_changed = true;
                    }
                }
            }
        }
        state.limits = next;
        meaningfully_changed
    }

    /// Updates per-agent region verdicts. Returns `true` if any agent's verdict changed.
    pub fn update_regions(&self, next: HashMap<String, RegionVerdict>) -> bool {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        if state.regions == next {
            return false;
        }
        state.regions = next;
        true
    }

    /// Updates authoritative manifest `write = true/false` lookup cache for plugin tools.
    pub fn update_tool_writes(&self, next: HashMap<(String, String), bool>) {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        state.tool_writes = next;
    }

    /// The agent's limits are old (or unknown) and it is enabled and ready to run.
    pub(in crate::flows::services::host) fn limits_wanted(&self, agent_id: &str) -> bool {
        let ready = {
            let state = self.inner.read().unwrap_or_else(|p| p.into_inner());
            state
                .agents
                .get(agent_id)
                .is_some_and(|a| a.enabled && a.ready)
        };
        ready && self.limits_stale_for(agent_id)
    }

    pub(in crate::flows::services::host) fn limits_stale_for(&self, agent_id: &str) -> bool {
        let state = self.inner.read().unwrap_or_else(|p| p.into_inner());
        let supports = state
            .agents
            .get(agent_id)
            .is_some_and(|a| a.capabilities.rate_limits);
        if !supports {
            return false;
        }
        state
            .limits
            .get(agent_id)
            .is_none_or(|(at, _)| at.elapsed() > LIMITS_STALE_AFTER)
    }
}
