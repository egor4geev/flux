//! The registry of agents: setting it up, and an agent's factory, descriptor, name and settings.

use std::collections::HashMap;
use std::sync::Arc;

use flux_agent::{AgentFactory, AgentRegistry, AgentSettings};
use gpui::App;
use serde_json::json;

use crate::base::model::agent_registry::GlobalAgentRegistry;
use crate::base::settings;

/// Registers all built-in agent factories at application startup.
pub fn init(cx: &mut App) {
    let mut registry = AgentRegistry::new();
    registry.register(Arc::new(flux_claude::ClaudeFactory::new()));
    registry.register(Arc::new(flux_acp::AcpFactory::gemini()));
    registry.register(Arc::new(flux_codex::CodexFactory::new()));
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

/// Returns all registered factories in registration order.
pub fn all_factories(cx: &App) -> Vec<Arc<dyn AgentFactory>> {
    registry(cx)
        .map(|reg| reg.all().to_vec())
        .unwrap_or_else(|| vec![Arc::new(flux_claude::ClaudeFactory::new())])
}

/// Returns the descriptor of `agent_id`, if registered.
pub fn descriptor(agent_id: &str, cx: &App) -> Option<flux_agent::AgentDescriptor> {
    factory(agent_id, cx).map(|f| f.descriptor().clone())
}

/// Returns the short display name of `agent_id` from the registry (`"Claude"`, `"Gemini"`,
/// `"ChatGPT"`, …), falling back to `agent_id` when unregistered.
pub fn display_name(agent_id: &str, cx: &App) -> String {
    descriptor(agent_id, cx)
        .map(|d| d.name)
        .unwrap_or_else(|| agent_id.to_string())
}

/// Builds runtime [`AgentSettings`] for `agent_id` from Flux's persisted settings.
pub fn agent_settings(agent_id: &str, cx: &App) -> AgentSettings {
    let agents = settings::agents(cx);
    if agent_id == "claude" {
        let claude = settings::claude(cx);
        let override_cfg = agents.overrides.get("claude");
        let mut custom = HashMap::new();
        custom.insert("show_limits".into(), json!(claude.show_limits));
        custom.insert("report_problems".into(), json!(claude.report_problems));
        custom.insert("answer_commands".into(), json!(claude.answer_commands));
        if let Some(cfg) = override_cfg {
            for (k, v) in &cfg.custom {
                custom.insert(k.clone(), v.clone());
            }
        }
        return AgentSettings {
            enabled: override_cfg.map_or(claude.enabled, |c| c.enabled),
            executable: override_cfg.and_then(|c| c.path.clone()).or(claude.path),
            model: override_cfg.and_then(|c| c.model.clone()).or(claude.model),
            effort: override_cfg
                .and_then(|c| c.effort.clone())
                .or(claude.effort),
            mode: override_cfg
                .and_then(|c| c.mode.clone())
                .or(claude.permission_mode),
            country_check: override_cfg.map_or(claude.country_check, |c| c.country_check),
            blocked_countries: override_cfg
                .map(|c| c.blocked_countries.clone())
                .unwrap_or(claude.blocked_countries),
            proxy: override_cfg
                .map(|c| c.proxy.clone())
                .unwrap_or(claude.proxy),
            extra_args: override_cfg
                .filter(|c| !c.extra_args.is_empty())
                .map(|c| c.extra_args.clone())
                .unwrap_or(claude.extra_args),
            custom,
        };
    }

    if let Some(cfg) = agents.overrides.get(agent_id) {
        return AgentSettings {
            enabled: cfg.enabled,
            executable: cfg.path.clone(),
            model: cfg.model.clone(),
            effort: cfg.effort.clone(),
            mode: cfg.mode.clone(),
            country_check: cfg.country_check,
            blocked_countries: cfg.blocked_countries.clone(),
            proxy: cfg.proxy.clone(),
            extra_args: cfg.extra_args.clone(),
            custom: cfg
                .custom
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        };
    }

    let default_blocked = factory(agent_id, cx)
        .map(|f| f.descriptor().default_blocked_countries.clone())
        .unwrap_or_else(|| vec!["RU".to_string()]);
    AgentSettings {
        blocked_countries: default_blocked,
        ..AgentSettings::default()
    }
}
