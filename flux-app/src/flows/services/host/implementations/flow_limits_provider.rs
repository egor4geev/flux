use std::time::{Duration, Instant};

use flux_agent::{AgentId, RateLimits};
use flux_flow::LimitsProvider;

use crate::flows::services::host::{FlowLimitsProvider, HostUiCommand};

impl LimitsProvider for FlowLimitsProvider {
    fn limits_for(&self, agent_id: &AgentId) -> Option<RateLimits> {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .limits
            .get(agent_id.as_str())
            .map(|(_, limits)| limits.clone())
    }

    fn refresh_stale(&self, agents: &[AgentId], wait: Duration) {
        // Only agents that can run: one signed out never gets fresh limits.
        let stale: Vec<&AgentId> = agents
            .iter()
            .filter(|id| self.mirrors.limits_wanted(id.as_str()))
            .collect();
        if stale.is_empty() {
            return;
        }
        for id in &stale {
            let _ = self
                .ui_tx
                .unbounded_send(HostUiCommand::RefreshLimitsIfStale(id.as_str().to_string()));
        }
        let started = Instant::now();
        while started.elapsed() < wait
            && stale
                .iter()
                .any(|id| self.mirrors.limits_stale_for(id.as_str()))
        {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}
