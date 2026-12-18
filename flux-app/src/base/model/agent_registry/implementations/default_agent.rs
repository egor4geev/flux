//! The default agent: the environment's choice, else the first one turned on.

use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::App;

use crate::base::model::agent_registry::{enabled_factories, registry};
use crate::base::settings;

/// Environment variable overriding the default agent ID (useful for testing and scenarios, e.g.
/// `FLUX_DEFAULT_AGENT=gemini`).
const DEFAULT_AGENT_ENV: &str = "FLUX_DEFAULT_AGENT";

/// Returns the preferred default agent factory if at least one agent is enabled.
///
/// Honors `FLUX_DEFAULT_AGENT` and `settings.json`'s `agents.default` when that agent is enabled;
/// otherwise falls back to the first enabled registered agent. Returns `None` when every agent is
/// turned off.
pub fn default_enabled_factory(cx: &App) -> Option<Arc<dyn AgentFactory>> {
    let enabled = enabled_factories(cx);
    if enabled.is_empty() {
        return None;
    }
    let preferred = std::env::var(DEFAULT_AGENT_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| settings::agents(cx).default);
    if let Some(id) = preferred.as_deref()
        && let Some(found) = enabled.iter().find(|f| f.descriptor().id.as_str() == id)
    {
        return Some(found.clone());
    }
    enabled.into_iter().next()
}

/// Returns the short display name of the active default agent (`"Gemini"`, `"Claude"`), or `None`
/// when no agent is enabled.
pub fn default_agent_name(cx: &App) -> Option<String> {
    default_enabled_factory(cx).map(|f| f.descriptor().name.clone())
}

/// Returns the user's preferred default agent factory (overridable via `FLUX_DEFAULT_AGENT` or
/// `settings.json`'s `agents.default`; defaults to the first enabled agent or Claude).
pub fn default_factory(cx: &App) -> Arc<dyn AgentFactory> {
    if let Some(enabled) = default_enabled_factory(cx) {
        return enabled;
    }
    let preferred = std::env::var(DEFAULT_AGENT_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| settings::agents(cx).default);
    registry(cx)
        .and_then(|reg| reg.default_factory(preferred.as_deref()).cloned())
        .unwrap_or_else(|| Arc::new(flux_claude::ClaudeFactory::new()))
}
