//! Writing the settings as JSON, section by section.

use serde_json::{Value, json};

use crate::model::settings::{
    AgentsSettings, EditorSettings, PanelsSettings, Settings, ToolZone, restore_unknown,
};

fn editor_json(editor: &EditorSettings) -> Value {
    json!({
        "soft_wrap_files": editor.soft_wrap_files,
        "soft_wrap_indent": editor.soft_wrap_indent,
        "soft_wrap_extra_indent": editor.soft_wrap_extra_indent,
        "soft_wrap_signs_current_line_only": editor.soft_wrap_signs_current_line_only,
        "close_brackets_and_quotes": editor.close_brackets_and_quotes,
        "debug_values": editor.debug_values,
    })
}

fn panels_json(panels: &PanelsSettings) -> Value {
    let zones: serde_json::Map<String, Value> = ToolZone::ALL
        .into_iter()
        .map(|zone| (zone.key().to_string(), Value::from(panels.tools.zone(zone))))
        .collect();
    json!({
        "first": panels.first.key(),
        "console": panels.console,
        "title_button": panels.title_button,
        "strips": panels.strips,
        "status_bar": panels.status_bar,
        "breadcrumbs": panels.breadcrumbs,
        "tools": zones,
        "status": panels.status,
    })
}

/// A size as it was typed: 12.5, not the f32's own digits.
fn size_json(size: f32) -> Value {
    let size = (f64::from(size) * 100.).round() / 100.;
    if size.fract() == 0. {
        Value::from(size as i64)
    } else {
        Value::from(size)
    }
}

fn proxy_json(proxy: &flux_agent::ProxyConfig) -> Value {
    match proxy {
        flux_agent::ProxyConfig::System => Value::from("system"),
        flux_agent::ProxyConfig::Direct => Value::from("direct"),
        flux_agent::ProxyConfig::Custom(url) => Value::from(url.as_str()),
    }
}

fn agents_json(agents: &AgentsSettings) -> Value {
    let mut map = serde_json::Map::new();
    if let Some(default) = &agents.default {
        map.insert("default".into(), Value::from(default.as_str()));
    }
    map.insert("diff_tabs".into(), Value::from(agents.diff_tabs));
    map.insert("flux_tools".into(), Value::from(agents.flux_tools));
    map.insert(
        "flux_instructions".into(),
        Value::from(agents.flux_instructions),
    );
    map.insert(
        "subagent_worktree".into(),
        Value::from(agents.subagent_worktree.key()),
    );
    map.insert(
        "share_selection".into(),
        Value::from(agents.share_selection),
    );
    map.insert(
        "restore_sessions".into(),
        Value::from(agents.restore_sessions),
    );
    map.insert("shell_commands".into(), Value::from(agents.shell_commands));
    map.insert(
        "system_notifications".into(),
        Value::from(agents.system_notifications),
    );
    map.insert("typing".into(), Value::from(agents.typing));
    map.insert(
        "typing_speed".into(),
        Value::from(f64::from(agents.typing_speed.factor())),
    );
    for (id, cfg) in &agents.overrides {
        map.insert(
            id.clone(),
            json!({
                "enabled": cfg.enabled,
                "path": cfg.path.as_ref().map(|p| p.to_string_lossy()),
                "model": cfg.model,
                "effort": cfg.effort,
                "mode": cfg.mode,
                "country_check": cfg.country_check,
                "blocked_countries": cfg.blocked_countries,
                "proxy": proxy_json(&cfg.proxy),
                "extra_args": cfg.extra_args,
                "custom": cfg.custom,
            }),
        );
    }
    Value::Object(map)
}

pub(in crate::model::settings) fn to_json(settings: &Settings) -> String {
    let mut value = known_json(settings);
    // Keep 0.10 profiles byte-for-byte compatible until the user opts out.
    if settings.agents.flux_instructions
        && let Some(map) = value["agents"].as_object_mut()
    {
        map.shift_remove("flux_instructions");
    }
    if !settings.share_usage_explicit
        && let Some(map) = value.as_object_mut()
    {
        map.shift_remove("share_usage");
    }
    restore_unknown(&mut value, &settings.unknown);
    serde_json::to_string_pretty(&value).unwrap_or_default() + "\n"
}

/// What the struct writes: every key Flux knows.
pub(in crate::model::settings) fn known_json(settings: &Settings) -> Value {
    json!({
        "profile": settings.profile,
        "language_servers": { "auto_install": settings.auto_install_servers },
        "git": {
            "update_method": settings.update_method.key(),
            "log_branches": settings.log_branches,
            "group_changed_files": settings.group_changed_files,
        },
        "notifications": {
            "do_not_disturb": settings.do_not_disturb,
            "groups": settings
                .notification_displays
                .iter()
                .map(|(key, display)| (key.clone(), Value::from(display.key())))
                .collect::<serde_json::Map<_, _>>(),
        },
        "share_usage": settings.share_usage,
        "terminal": { "confirm_terminate": settings.confirm_terminate },
        "plugins": {
            "disabled": settings.disabled_plugins.iter().collect::<Vec<_>>(),
            "dev": settings
                .dev_plugins
                .iter()
                .map(|dir| dir.to_string_lossy())
                .collect::<Vec<_>>(),
            "settings": settings.plugin_values,
            "confirm_tools": settings.confirm_plugin_tools,
            "check_updates": settings.check_plugin_updates,
            "ignored_suggestions": settings.ignored_suggestions.iter().collect::<Vec<_>>(),
        },
        "appearance": {
            "theme": settings.appearance.theme,
            "sync_with_os": settings.appearance.sync_with_os,
            "light_theme": settings.appearance.light_theme,
            "dark_theme": settings.appearance.dark_theme,
            "accent": settings.appearance.accent.key(),
            "syntax": settings.appearance.syntax,
            "icon_theme": settings.appearance.icon_theme,
            "language": settings.appearance.language.key(),
            "ui_style": settings.appearance.ui_style.key(),
            // 0.9, not the f32's 0.8999999761581421.
            "ui_scale": (f64::from(settings.appearance.ui_scale) * 100.).round() / 100.,
            "density": settings.appearance.density.key(),
            "icon_size": size_json(settings.appearance.icon_size),
            "ui_font": settings.appearance.ui_font,
            "code_font": settings.appearance.code_font,
            "code_size": settings.appearance.code_size.map(size_json),
            "animations": settings.appearance.animations,
        },
        "landscape": {
            "scene": settings.landscape.scene.key(),
            "time": settings.landscape.time.key(),
            "motion": settings.landscape.motion,
        },
        "panels": panels_json(&settings.panels),
        "claude": {
            "enabled": settings.claude.enabled,
            "path": settings.claude.path.as_ref().map(|path| path.to_string_lossy()),
            "model": settings.claude.model,
            "effort": settings.claude.effort,
            "permission_mode": settings.claude.permission_mode,
            "diff_tabs": settings.claude.diff_tabs,
            "share_selection": settings.claude.share_selection,
            "show_limits": settings.claude.show_limits,
            "extra_args": settings.claude.extra_args,
            "restore_sessions": settings.claude.restore_sessions,
            "flux_tools": settings.claude.flux_tools,
            "report_problems": settings.claude.report_problems,
            "answer_commands": settings.claude.answer_commands,
            "system_notifications": settings.claude.system_notifications,
            "country_check": settings.claude.country_check,
            "blocked_countries": settings.claude.blocked_countries,
            "proxy": proxy_json(&settings.claude.proxy),
        },
        "agents": agents_json(&settings.agents),
        "projects": {
            "open_in": settings.projects.open_in.key(),
            "reopen": settings.projects.reopen,
        },
        "markdown": { "layout": settings.markdown_layout.key() },
        "editor": editor_json(&settings.editor),
        "welcome": { "whats_new": settings.welcome.whats_new },
        "updates": {
            "check_automatically": settings.updates.check_automatically,
            "channel": settings.updates.channel.key(),
        },
        "memory": { "status_bar": settings.memory_in_status_bar },
        "boards": { "shared_sites": settings.shared_board_sites },
        "lsp": settings.lsp,
    })
}

#[test]
fn usage_preference_preserves_absence_and_both_explicit_choices() {
    for choice in [None, Some(false), Some(true)] {
        let input = choice.map_or_else(|| json!({}), |value| json!({"share_usage":value}));
        let parsed = crate::model::settings::parse(&input.to_string());
        assert_eq!(
            parsed.share_usage,
            choice.unwrap_or_else(crate::telemetry::default_share_usage)
        );
        let output = serde_json::from_str::<Value>(&to_json(&parsed)).unwrap_or_default();
        assert_eq!(output.get("share_usage"), input.get("share_usage"));
    }
}
