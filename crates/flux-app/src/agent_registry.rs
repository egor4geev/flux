//! App-wide registry of coding agent factories ([`flux_agent::AgentRegistry`]).
//!
//! This is the only module in `flux-app` that names concrete agent crates (`flux-claude`, and
//! `flux-acp` in part 2). Everything else in the application — windows, console, chat, composer,
//! cards, commit panel, region guard, settings, and the remote plugin hub — talks exclusively to
//! [`flux_agent::AgentFactory`], [`flux_agent::AgentConnection`], [`flux_agent::Session`], and
//! [`flux_agent::Capabilities`].

use std::collections::HashMap;
use std::sync::Arc;

use flux_agent::{AgentFactory, AgentRegistry, AgentSettings, ProxyConfig};
use gpui::{App, Global};
use serde_json::json;

use crate::settings;

struct GlobalAgentRegistry(AgentRegistry);

impl Global for GlobalAgentRegistry {}

/// Registers all built-in agent factories at application startup.
pub fn init(cx: &mut App) {
    let mut registry = AgentRegistry::new();
    registry.register(Arc::new(flux_claude::ClaudeFactory::new()));
    cx.set_global(GlobalAgentRegistry(registry));
}

/// Returns the registered factories, if initialized.
pub fn registry(cx: &App) -> Option<&AgentRegistry> {
    cx.try_global::<GlobalAgentRegistry>().map(|g| &g.0)
}

/// Returns the factory with `id`, if registered.
pub fn factory(id: &str, cx: &App) -> Option<Arc<dyn AgentFactory>> {
    registry(cx).and_then(|reg| reg.get(id).cloned())
}

/// Returns the user's preferred default agent factory (in part 1, always Claude).
pub fn default_factory(cx: &App) -> Arc<dyn AgentFactory> {
    registry(cx)
        .and_then(|reg| reg.default_factory(None).cloned())
        .unwrap_or_else(|| Arc::new(flux_claude::ClaudeFactory::new()))
}

/// Builds runtime [`AgentSettings`] for `agent_id` from Flux's persisted settings.
pub fn agent_settings(agent_id: &str, cx: &App) -> AgentSettings {
    let claude = settings::claude(cx);
    let mut custom = HashMap::new();
    if agent_id == "claude" {
        custom.insert("show_limits".into(), json!(claude.show_limits));
        custom.insert("report_problems".into(), json!(claude.report_problems));
        custom.insert("answer_commands".into(), json!(claude.answer_commands));
    }
    AgentSettings {
        enabled: claude.enabled,
        executable: claude.path,
        model: claude.model,
        effort: claude.effort,
        mode: claude.permission_mode,
        country_check: claude.country_check,
        blocked_countries: claude.blocked_countries,
        proxy: ProxyConfig::System,
        extra_args: claude.extra_args,
        custom,
    }
}
