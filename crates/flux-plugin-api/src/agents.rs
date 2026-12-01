//! Coding agents configured in Flux (API 0.7): Claude, Gemini, and any future factory.
//!
//! Available in window instances and services alike, with no special permission. Subscribe to
//! `Event::AgentsChanged` to keep button labels and agent lists updated when the user switches
//! the default agent, enables/disables an agent, or signs in.

pub use crate::host::agents::AgentInfo;

use crate::host::agents as raw;

/// The active default agent (enabled); `None` when every agent is turned off in Settings → Agents.
pub fn default() -> Option<AgentInfo> {
    raw::default_agent()
}

/// Every registered coding agent, in Flux's display order.
pub fn list() -> Vec<AgentInfo> {
    raw::list_agents()
}

/// Opens Settings → Agents in Flux (for a "Connect an agent…" fallback button).
pub fn open_settings() {
    raw::open_settings()
}
