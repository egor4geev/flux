//! The coding agents' settings, the old Claude section moved into them.

use std::collections::BTreeMap;

use gpui::App;
use serde_json::{Value, json};

use crate::model::settings::{AgentConfig, AgentsSettings, ClaudeSettings, Settings, save};

/// Claude Code's settings (kept in sync with [`AgentsSettings`] for legacy callers).
pub fn claude(cx: &App) -> ClaudeSettings {
    cx.try_global::<Settings>()
        .map(effective_claude_settings)
        .unwrap_or_default()
}

fn effective_claude_settings(settings: &Settings) -> ClaudeSettings {
    let mut out = settings.claude.clone();
    out.diff_tabs = settings.agents.diff_tabs;
    out.flux_tools = settings.agents.flux_tools;
    out.share_selection = settings.agents.share_selection;
    out.restore_sessions = settings.agents.restore_sessions;
    out.system_notifications = settings.agents.system_notifications;
    if let Some(cfg) = settings.agents.overrides.get("claude") {
        out.enabled = cfg.enabled;
        out.path = cfg.path.clone();
        out.model = cfg.model.clone();
        out.effort = cfg.effort.clone();
        out.permission_mode = cfg.mode.clone();
        out.country_check = cfg.country_check;
        out.blocked_countries = cfg.blocked_countries.clone();
        out.proxy = cfg.proxy.clone();
        out.extra_args = cfg.extra_args.clone();
        if let Some(v) = cfg.custom.get("show_limits").and_then(Value::as_bool) {
            out.show_limits = v;
        }
        if let Some(v) = cfg.custom.get("report_problems").and_then(Value::as_bool) {
            out.report_problems = v;
        }
        if let Some(v) = cfg.custom.get("answer_commands").and_then(Value::as_bool) {
            out.answer_commands = v;
        }
    }
    out
}

fn claude_to_agent_config(claude: &ClaudeSettings) -> AgentConfig {
    let mut custom = BTreeMap::new();
    custom.insert("show_limits".into(), json!(claude.show_limits));
    custom.insert("report_problems".into(), json!(claude.report_problems));
    custom.insert("answer_commands".into(), json!(claude.answer_commands));
    AgentConfig {
        enabled: claude.enabled,
        path: claude.path.clone(),
        model: claude.model.clone(),
        effort: claude.effort.clone(),
        mode: claude.permission_mode.clone(),
        country_check: claude.country_check,
        blocked_countries: claude.blocked_countries.clone(),
        proxy: claude.proxy.clone(),
        extra_args: claude.extra_args.clone(),
        custom,
    }
}

pub(in crate::model::settings) fn sync_claude_into_agents(
    claude: &ClaudeSettings,
    agents: &mut AgentsSettings,
) {
    agents.diff_tabs = claude.diff_tabs;
    agents.flux_tools = claude.flux_tools;
    agents.share_selection = claude.share_selection;
    agents.restore_sessions = claude.restore_sessions;
    agents.system_notifications = claude.system_notifications;
    let entry = agents.overrides.entry("claude".to_string()).or_default();
    entry.enabled = claude.enabled;
    entry.path = claude.path.clone();
    entry.model = claude.model.clone();
    entry.effort = claude.effort.clone();
    entry.mode = claude.permission_mode.clone();
    entry.country_check = claude.country_check;
    entry.blocked_countries = claude.blocked_countries.clone();
    entry.proxy = claude.proxy.clone();
    entry.extra_args = claude.extra_args.clone();
    entry
        .custom
        .insert("show_limits".into(), json!(claude.show_limits));
    entry
        .custom
        .insert("report_problems".into(), json!(claude.report_problems));
    entry
        .custom
        .insert("answer_commands".into(), json!(claude.answer_commands));
}

/// Multi-agent settings (`agents`).
pub fn agents(cx: &App) -> AgentsSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.agents.clone())
        .unwrap_or_default()
}

/// Changes multi-agent settings and saves them, keeping legacy `claude` fields synced.
pub fn update_agents(cx: &mut App, change: impl FnOnce(&mut AgentsSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.agents);
    settings.claude = effective_claude_settings(settings);
    save(settings);
}

/// Returns the persisted [`AgentConfig`] for `agent_id`, falling back to defaults.
pub fn agent_config(agent_id: &str, cx: &App) -> AgentConfig {
    let Some(settings) = cx.try_global::<Settings>() else {
        return AgentConfig::default();
    };
    if let Some(cfg) = settings.agents.overrides.get(agent_id) {
        return cfg.clone();
    }
    if agent_id == "claude" {
        return claude_to_agent_config(&effective_claude_settings(settings));
    }
    AgentConfig::default()
}

/// Updates the persisted [`AgentConfig`] for `agent_id` and saves settings.
pub fn update_agent_config(agent_id: &str, cx: &mut App, change: impl FnOnce(&mut AgentConfig)) {
    let settings = cx.default_global::<Settings>();
    if agent_id == "claude" && !settings.agents.overrides.contains_key("claude") {
        let initial = claude_to_agent_config(&effective_claude_settings(settings));
        settings.agents.overrides.insert("claude".into(), initial);
    }
    let entry = settings
        .agents
        .overrides
        .entry(agent_id.to_string())
        .or_default();
    change(entry);
    settings.claude = effective_claude_settings(settings);
    save(settings);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{parse_file, to_json};
    use std::path::PathBuf;

    #[test]
    fn flux_instructions_can_be_disabled_and_reenabled() {
        let mut settings = parse_file(r#"{"agents":{"flux_instructions":true}}"#).unwrap();
        assert!(settings.agents.flux_instructions);
        settings.agents.flux_instructions = false;
        let mut saved = parse_file(&to_json(&settings)).unwrap();
        assert!(!saved.agents.flux_instructions);
        saved.agents.flux_instructions = true;
        assert!(
            parse_file(&to_json(&saved))
                .unwrap()
                .agents
                .flux_instructions
        );
    }

    #[test]
    fn keys_a_newer_flux_wrote_into_an_agent_are_kept() {
        let text = r#"{
            "agents": {
                "default": "gemini",
                "later_shared": 1,
                "gemini": { "enabled": false, "sandbox": { "on": true }, "custom": { "k": 2 } },
                "claude": { "permission_mode": "plan" }
            }
        }"#;
        let mut settings = parse_file(text).unwrap();
        assert!(!settings.agents.overrides["gemini"].enabled);
        assert_eq!(
            settings.agents.overrides["claude"].mode.as_deref(),
            Some("plan")
        );
        // Flux changes what it knows; the agent's unknown keys are written back as they were.
        if let Some(gemini) = settings.agents.overrides.get_mut("gemini") {
            gemini.model = Some("fast".to_string());
        }
        if let Some(claude) = settings.agents.overrides.get_mut("claude") {
            claude.mode = None;
        }
        let written: Value = serde_json::from_str(&to_json(&settings)).unwrap();
        let gemini = &written["agents"]["gemini"];
        assert_eq!(gemini["sandbox"], json!({ "on": true }));
        assert_eq!(gemini["enabled"], json!(false));
        assert_eq!(gemini["model"], json!("fast"));
        assert_eq!(gemini["custom"], json!({ "k": 2 }));
        assert_eq!(written["agents"]["later_shared"], json!(1));
        // A legacy key read as `mode` isn't kept: a cleared mode stays cleared.
        assert_eq!(written["agents"]["claude"].get("permission_mode"), None);
        let reread = parse_file(&to_json(&settings)).unwrap();
        assert_eq!(reread.agents.overrides["claude"].mode, None);
        // And the round trip is stable.
        assert_eq!(reread, settings);
    }

    #[test]
    fn migrates_legacy_claude_section_into_agents() {
        let legacy = r#"{
            "claude": {
                "enabled": false,
                "path": "/opt/bin/claude",
                "model": "opus",
                "effort": "high",
                "permission_mode": "plan",
                "diff_tabs": false,
                "flux_tools": false,
                "share_selection": false,
                "restore_sessions": false,
                "system_notifications": false,
                "show_limits": false,
                "report_problems": false,
                "answer_commands": false,
                "blocked_countries": ["RU", "BY"],
                "proxy": "direct"
            }
        }"#;
        let parsed = parse_file(legacy).unwrap();
        assert!(!parsed.agents.diff_tabs);
        assert!(!parsed.agents.flux_tools);
        assert!(!parsed.agents.share_selection);
        assert!(!parsed.agents.restore_sessions);
        assert!(!parsed.agents.system_notifications);
        let claude = parsed
            .agents
            .overrides
            .get("claude")
            .expect("claude migrated");
        assert!(!claude.enabled);
        assert_eq!(claude.path, Some(PathBuf::from("/opt/bin/claude")));
        assert_eq!(claude.model.as_deref(), Some("opus"));
        assert_eq!(claude.effort.as_deref(), Some("high"));
        assert_eq!(claude.mode.as_deref(), Some("plan"));
        assert_eq!(claude.blocked_countries, vec!["RU", "BY"]);
        assert_eq!(claude.proxy, flux_agent::ProxyConfig::Direct);
        assert_eq!(claude.custom.get("show_limits"), Some(&json!(false)));
        assert_eq!(claude.custom.get("report_problems"), Some(&json!(false)));
        assert_eq!(claude.custom.get("answer_commands"), Some(&json!(false)));
    }
}
