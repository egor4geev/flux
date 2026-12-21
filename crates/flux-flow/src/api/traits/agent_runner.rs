use flux_agent::AgentId;

use crate::api::{AgentRunRequest, AgentRunResult, RunId};

/// Executes and manages background agent sessions (`ClaudeHub` / `ClaudeStore` in `flux-app`).
pub trait AgentRunner: Send + Sync {
    fn run(&self, request: AgentRunRequest) -> Result<AgentRunResult, String>;

    /// Stops an in-flight run immediately (called by the global kill switch).
    fn cancel_run(&self, _run_id: &RunId) {}

    /// Closes an idle live agent process to free memory (e.g. after 10 min without events).
    /// Its `session_id` may still be resumed later if the agent supports `Capabilities::history`.
    fn close_session(&self, _agent_id: &AgentId, _session_id: &str) {}
}
