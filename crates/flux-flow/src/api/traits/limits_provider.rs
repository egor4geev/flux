use std::time::Duration;

use flux_agent::{AgentId, RateLimits};

/// Subscription quota snapshots (mirrors `LatestLimits` in `flux-app/src/agents/store.rs`).
pub trait LimitsProvider: Send + Sync {
    fn limits_for(&self, agent_id: &AgentId) -> Option<RateLimits>;

    /// Asks for fresh limits of `agents` whose cached ones are old, waiting up to `wait` for
    /// them: a router decides right after. By default there is nothing to refresh.
    fn refresh_stale(&self, _agents: &[AgentId], _wait: Duration) {}
}
