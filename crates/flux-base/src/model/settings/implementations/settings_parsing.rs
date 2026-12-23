//! Reading the file's JSON: the sections, the proxy, the keys Flux doesn't know.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

use crate::model::settings::{
    AgentConfig, AgentsSettings, AppearanceSettings, CODE_SIZES, ClaudeSettings, Density,
    EditorSettings, FileError, FirstPanel, ICON_SIZES, LandscapeScene, LandscapeSettings,
    LandscapeTime, LanguageChoice, MarkdownLayout, NOT_AN_OBJECT, OpenProjectIn, PanelsSettings,
    ProjectSettings, Settings, SubagentWorktree, ToolLayout, ToolZone, UiStyle, UpdatePreference,
    UpdateSettings, WelcomeSettings, known_json, sync_claude_into_agents,
};
use crate::notification_center::Display;

/// Broken files fall back to the defaults.
#[cfg(test)]
pub(in crate::model::settings) fn parse(text: &str) -> Settings {
    parse_value(&serde_json::from_str(text).unwrap_or(Value::Null))
}

/// The settings `text` holds (part 10.5): a JSON object; an empty file is the defaults. Anything
/// else is an error with the place the parser stopped at.
pub fn parse_file(text: &str) -> Result<Settings, FileError> {
    if text.trim().is_empty() {
        return Ok(Settings::default());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(value) if value.is_object() => Ok(parse_value(&value)),
        Ok(_) => Err(FileError {
            message: NOT_AN_OBJECT.to_string(),
            line: 1,
            column: 1,
        }),
        Err(err) => {
            // "expected `,` or `}` at line 3 column 5" — the place goes apart.
            let message = err.to_string();
            let message = match message.rfind(" at line ") {
                Some(at) => message[..at].to_string(),
                None => message,
            };
            Err(FileError {
                message,
                line: err.line(),
                column: err.column(),
            })
        }
    }
}

/// The settings of a parsed file: values of the wrong type fall back to the defaults; keys Flux
/// doesn't know are kept ([`Settings::unknown`]).
fn parse_value(value: &Value) -> Settings {
    let defaults = Settings::default();
    let mut settings = Settings {
        auto_install_servers: value["language_servers"]["auto_install"]
            .as_bool()
            .unwrap_or(defaults.auto_install_servers),
        update_method: value["git"]["update_method"]
            .as_str()
            .and_then(UpdatePreference::from_key)
            .unwrap_or(defaults.update_method),
        do_not_disturb: value["notifications"]["do_not_disturb"]
            .as_bool()
            .unwrap_or(defaults.do_not_disturb),
        notification_displays: value["notifications"]["groups"]
            .as_object()
            .map(|groups| {
                groups
                    .iter()
                    .filter_map(|(key, display)| {
                        Some((key.clone(), Display::from_key(display.as_str()?)?))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        confirm_terminate: value["terminal"]["confirm_terminate"]
            .as_bool()
            .unwrap_or(defaults.confirm_terminate),
        disabled_plugins: value["plugins"]["disabled"]
            .as_array()
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| Some(id.as_str()?.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        dev_plugins: value["plugins"]["dev"]
            .as_array()
            .map(|dirs| {
                dirs.iter()
                    .filter_map(|dir| Some(PathBuf::from(dir.as_str()?)))
                    .collect()
            })
            .unwrap_or_default(),
        plugin_values: value["plugins"]["settings"]
            .as_object()
            .map(|plugins| {
                plugins
                    .iter()
                    .filter_map(|(id, values)| Some((id.clone(), values.as_object()?.clone())))
                    .collect()
            })
            .unwrap_or_default(),
        confirm_plugin_tools: value["plugins"]["confirm_tools"]
            .as_object()
            .map(|plugins| {
                plugins
                    .iter()
                    .filter_map(|(id, tools)| {
                        let parsed: BTreeMap<String, bool> = tools
                            .as_object()?
                            .iter()
                            .filter_map(|(tool, ask)| Some((tool.clone(), ask.as_bool()?)))
                            .collect();
                        (!parsed.is_empty()).then(|| (id.clone(), parsed))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        claude: parse_claude(&value["claude"]),
        appearance: parse_appearance(&value["appearance"]),
        landscape: parse_landscape(&value["landscape"]),
        panels: parse_panels(&value["panels"]),
        check_plugin_updates: value["plugins"]["check_updates"]
            .as_bool()
            .unwrap_or(defaults.check_plugin_updates),
        ignored_suggestions: value["plugins"]["ignored_suggestions"]
            .as_array()
            .map(|kinds| {
                kinds
                    .iter()
                    .filter_map(|kind| Some(kind.as_str()?.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        projects: parse_projects(&value["projects"]),
        markdown_layout: value["markdown"]["layout"]
            .as_str()
            .and_then(MarkdownLayout::from_key)
            .unwrap_or_default(),
        editor: parse_editor(&value["editor"]),
        welcome: WelcomeSettings {
            whats_new: value["welcome"]["whats_new"]
                .as_bool()
                .unwrap_or(defaults.welcome.whats_new),
        },
        updates: UpdateSettings {
            check_automatically: value["updates"]["check_automatically"]
                .as_bool()
                .unwrap_or(defaults.updates.check_automatically),
            channel: value["updates"]["channel"]
                .as_str()
                .and_then(flux_update::Channel::from_key)
                .unwrap_or(defaults.updates.channel),
        },
        memory_in_status_bar: value["memory"]["status_bar"]
            .as_bool()
            .unwrap_or(defaults.memory_in_status_bar),
        lsp: value["lsp"].as_object().cloned().unwrap_or_default(),
        agents: parse_agents(&value["agents"], &value["claude"]),
        ..defaults
    };
    settings.unknown = unknown_keys(value, &known_json(&settings));
    settings
}

/// The keys of `raw` that the struct doesn't write (`known`): top-level ones, those inside the
/// objects both have (`appearance.something_new`), and those inside each agent's entry
/// (`agents.gemini.something_new`).
fn unknown_keys(raw: &Value, known: &Value) -> serde_json::Map<String, Value> {
    let (Some(raw), Some(known)) = (raw.as_object(), known.as_object()) else {
        return serde_json::Map::new();
    };
    let mut unknown = serde_json::Map::new();
    for (key, value) in raw {
        match (known.get(key), value) {
            (None, _) => {
                unknown.insert(key.clone(), value.clone());
            }
            (Some(Value::Object(known)), Value::Object(value)) => {
                let mut inner: serde_json::Map<String, Value> = value
                    .iter()
                    .filter(|(key, _)| !known.contains_key(*key))
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
                if key == "agents" {
                    inner.extend(unknown_agent_keys(value, known));
                }
                if !inner.is_empty() {
                    unknown.insert(key.clone(), Value::Object(inner));
                }
            }
            _ => {}
        }
    }
    unknown
}

/// The unknown keys inside each `agents.<id>` entry, by agent id. A legacy key Flux has read and
/// writes anew under its own name isn't kept: it would come back over the new one.
fn unknown_agent_keys(
    raw: &serde_json::Map<String, Value>,
    known: &serde_json::Map<String, Value>,
) -> serde_json::Map<String, Value> {
    const READ_AS_OTHERS: &[&str] = &["permission_mode"];
    raw.iter()
        .filter_map(|(id, entry)| {
            let (Some(Value::Object(known)), Value::Object(entry)) = (known.get(id), entry) else {
                return None;
            };
            let kept: serde_json::Map<String, Value> = entry
                .iter()
                .filter(|(key, _)| {
                    !known.contains_key(*key) && !READ_AS_OTHERS.contains(&key.as_str())
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            (!kept.is_empty()).then(|| (id.clone(), Value::Object(kept)))
        })
        .collect()
}

/// Puts the kept unknown keys back among those the struct writes, objects into objects.
pub(in crate::model::settings) fn restore_unknown(
    value: &mut Value,
    unknown: &serde_json::Map<String, Value>,
) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    for (key, kept) in unknown {
        match (object.get_mut(key), kept) {
            (None, _) => {
                object.insert(key.clone(), kept.clone());
            }
            (Some(inner @ Value::Object(_)), Value::Object(kept)) => restore_unknown(inner, kept),
            _ => {}
        }
    }
}

fn parse_projects(value: &Value) -> ProjectSettings {
    let defaults = ProjectSettings::default();
    ProjectSettings {
        open_in: value["open_in"]
            .as_str()
            .and_then(OpenProjectIn::from_key)
            .unwrap_or(defaults.open_in),
        reopen: value["reopen"].as_bool().unwrap_or(defaults.reopen),
    }
}

fn parse_editor(value: &Value) -> EditorSettings {
    let defaults = EditorSettings::default();
    EditorSettings {
        soft_wrap_files: value["soft_wrap_files"]
            .as_array()
            .map(|masks| {
                masks
                    .iter()
                    .filter_map(|mask| Some(mask.as_str()?.to_string()))
                    .collect()
            })
            .unwrap_or(defaults.soft_wrap_files),
        soft_wrap_indent: value["soft_wrap_indent"]
            .as_bool()
            .unwrap_or(defaults.soft_wrap_indent),
        soft_wrap_extra_indent: value["soft_wrap_extra_indent"]
            .as_u64()
            .map_or(defaults.soft_wrap_extra_indent, |spaces| {
                spaces.min(16) as u32
            }),
        soft_wrap_signs_current_line_only: value["soft_wrap_signs_current_line_only"]
            .as_bool()
            .unwrap_or(defaults.soft_wrap_signs_current_line_only),
    }
}

/// A size in pixels, kept within its limits; anything but a number is none.
fn parse_size(value: &Value, limits: std::ops::RangeInclusive<f32>) -> Option<f32> {
    value
        .as_f64()
        .map(|size| size as f32)
        .filter(|size| size.is_finite())
        .map(|size| size.clamp(*limits.start(), *limits.end()))
}

fn parse_landscape(value: &Value) -> LandscapeSettings {
    let defaults = LandscapeSettings::default();
    LandscapeSettings {
        scene: value["scene"]
            .as_str()
            .and_then(LandscapeScene::from_key)
            .unwrap_or(defaults.scene),
        time: value["time"]
            .as_str()
            .and_then(LandscapeTime::from_key)
            .unwrap_or(defaults.time),
        motion: value["motion"].as_bool().unwrap_or(defaults.motion),
    }
}

fn parse_panels(value: &Value) -> PanelsSettings {
    let defaults = PanelsSettings::default();
    PanelsSettings {
        first: value["first"]
            .as_str()
            .and_then(FirstPanel::from_key)
            .unwrap_or(defaults.first),
        console: value["console"].as_bool().unwrap_or(defaults.console),
        tools: parse_tools(&value["tools"]),
        status: value["status"]
            .as_object()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|(id, shown)| Some((id.clone(), shown.as_bool()?)))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// The places of the tools; a tool listed twice stands where it is named first.
fn parse_tools(value: &Value) -> ToolLayout {
    let mut layout = ToolLayout::default();
    for zone in ToolZone::ALL {
        for id in value[zone.key()].as_array().into_iter().flatten() {
            let Some(id) = id.as_str().filter(|id| !id.is_empty()) else {
                continue;
            };
            if layout.placed(id).is_none() {
                layout.zone_mut(zone).push(id.to_string());
            }
        }
    }
    layout
}

fn parse_appearance(value: &Value) -> AppearanceSettings {
    let defaults = AppearanceSettings::default();
    let text = |key: &str| {
        value[key]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    AppearanceSettings {
        theme: text("theme"),
        sync_with_os: value["sync_with_os"].as_bool().unwrap_or(false),
        light_theme: text("light_theme"),
        dark_theme: text("dark_theme"),
        icon_theme: text("icon_theme"),
        language: value["language"]
            .as_str()
            .and_then(LanguageChoice::from_key)
            .unwrap_or_default(),
        ui_style: value["ui_style"]
            .as_str()
            .and_then(UiStyle::from_key)
            .unwrap_or_default(),
        ui_scale: value["ui_scale"]
            .as_f64()
            .map(|scale| scale as f32)
            .filter(|scale| scale.is_finite())
            .map_or(1., crate::ui_scale::clamp),
        density: value["density"]
            .as_str()
            .and_then(Density::from_key)
            .unwrap_or_default(),
        icon_size: parse_size(&value["icon_size"], ICON_SIZES).unwrap_or(defaults.icon_size),
        code_font: text("code_font"),
        code_size: parse_size(&value["code_size"], CODE_SIZES),
        animations: value["animations"].as_bool().unwrap_or(true),
    }
}

fn parse_claude(value: &Value) -> ClaudeSettings {
    let defaults = ClaudeSettings::default();
    let text = |key: &str| {
        value[key]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    ClaudeSettings {
        enabled: value["enabled"].as_bool().unwrap_or(defaults.enabled),
        path: text("path").map(PathBuf::from),
        model: text("model"),
        effort: text("effort"),
        permission_mode: text("permission_mode"),
        diff_tabs: value["diff_tabs"].as_bool().unwrap_or(defaults.diff_tabs),
        share_selection: value["share_selection"]
            .as_bool()
            .unwrap_or(defaults.share_selection),
        show_limits: value["show_limits"]
            .as_bool()
            .unwrap_or(defaults.show_limits),
        extra_args: value["extra_args"]
            .as_array()
            .map(|args| {
                args.iter()
                    .filter_map(|arg| Some(arg.as_str()?.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        restore_sessions: value["restore_sessions"]
            .as_bool()
            .unwrap_or(defaults.restore_sessions),
        flux_tools: value["flux_tools"].as_bool().unwrap_or(defaults.flux_tools),
        report_problems: value["report_problems"]
            .as_bool()
            .unwrap_or(defaults.report_problems),
        answer_commands: value["answer_commands"]
            .as_bool()
            .unwrap_or(defaults.answer_commands),
        system_notifications: value["system_notifications"]
            .as_bool()
            .unwrap_or(defaults.system_notifications),
        country_check: value["country_check"]
            .as_bool()
            .unwrap_or(defaults.country_check),
        // An empty list stays empty (then only a country that can't be told blocks Claude).
        blocked_countries: value["blocked_countries"]
            .as_array()
            .map(|codes| {
                codes
                    .iter()
                    .filter_map(|code| flux_agent::region::normalize(code.as_str()?))
                    .collect()
            })
            .unwrap_or(defaults.blocked_countries),
        proxy: parse_proxy(&value["proxy"]),
    }
}

/// Whether `url` is a proxy address an agent and the country check can use: `http`, `https`,
/// `socks4`, `socks4a`, `socks5` or `socks5h`, `://`, a host (with `user:password@` if any) and,
/// if any, a port 1–65535.
pub fn proxy_url_valid(url: &str) -> bool {
    const SCHEMES: &[&str] = &["http", "https", "socks4", "socks4a", "socks5", "socks5h"];
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let (host, port) = match host_port.rsplit_once(':') {
        // An IPv6 address keeps its colons inside the brackets.
        Some((host, port)) if !port.contains(']') => (host, Some(port)),
        _ => (host_port, None),
    };
    !host.is_empty() && port.is_none_or(|port| port.parse::<u16>().is_ok_and(|port| port > 0))
}

fn parse_proxy(value: &Value) -> flux_agent::ProxyConfig {
    match value.as_str().map(str::trim) {
        None | Some("") | Some("system") => flux_agent::ProxyConfig::System,
        Some("direct") => flux_agent::ProxyConfig::Direct,
        Some(url) => flux_agent::ProxyConfig::Custom(url.to_string()),
    }
}

const SHARED_AGENT_KEYS: &[&str] = &[
    "default",
    "diff_tabs",
    "flux_tools",
    "subagent_worktree",
    "share_selection",
    "restore_sessions",
    "shell_commands",
    "system_notifications",
];

fn parse_agents(value: &Value, legacy_claude: &Value) -> AgentsSettings {
    let defaults = AgentsSettings::default();
    let Some(obj) = value.as_object() else {
        // One-time migration from pre-multi-agent settings that only had `"claude"`.
        if legacy_claude.is_object() {
            let claude = parse_claude(legacy_claude);
            let mut migrated = defaults;
            sync_claude_into_agents(&claude, &mut migrated);
            return migrated;
        }
        return defaults;
    };
    let default = obj
        .get("default")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let legacy = legacy_claude
        .is_object()
        .then(|| parse_claude(legacy_claude));
    let mut overrides = BTreeMap::new();
    for (key, entry) in obj {
        if SHARED_AGENT_KEYS.contains(&key.as_str()) {
            continue;
        }
        if entry.is_object() {
            overrides.insert(key.clone(), parse_agent_config(entry));
        }
    }
    AgentsSettings {
        default,
        diff_tabs: obj
            .get("diff_tabs")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| legacy.as_ref().map_or(defaults.diff_tabs, |c| c.diff_tabs)),
        flux_tools: obj
            .get("flux_tools")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                legacy
                    .as_ref()
                    .map_or(defaults.flux_tools, |c| c.flux_tools)
            }),
        subagent_worktree: obj
            .get("subagent_worktree")
            .and_then(Value::as_str)
            .and_then(SubagentWorktree::from_key)
            .unwrap_or(defaults.subagent_worktree),
        share_selection: obj
            .get("share_selection")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                legacy
                    .as_ref()
                    .map_or(defaults.share_selection, |c| c.share_selection)
            }),
        restore_sessions: obj
            .get("restore_sessions")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                legacy
                    .as_ref()
                    .map_or(defaults.restore_sessions, |c| c.restore_sessions)
            }),
        shell_commands: obj
            .get("shell_commands")
            .and_then(Value::as_bool)
            .unwrap_or(defaults.shell_commands),
        system_notifications: obj
            .get("system_notifications")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                legacy
                    .as_ref()
                    .map_or(defaults.system_notifications, |c| c.system_notifications)
            }),
        overrides,
    }
}

fn parse_agent_config(value: &Value) -> AgentConfig {
    let defaults = AgentConfig::default();
    let text = |key: &str| {
        value[key]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    AgentConfig {
        enabled: value["enabled"].as_bool().unwrap_or(defaults.enabled),
        path: text("path").map(PathBuf::from),
        model: text("model"),
        effort: text("effort"),
        mode: text("mode").or_else(|| text("permission_mode")),
        country_check: value["country_check"]
            .as_bool()
            .unwrap_or(defaults.country_check),
        blocked_countries: value["blocked_countries"]
            .as_array()
            .map(|codes| {
                codes
                    .iter()
                    .filter_map(|code| flux_agent::region::normalize(code.as_str()?))
                    .collect()
            })
            .unwrap_or(defaults.blocked_countries),
        proxy: parse_proxy(&value["proxy"]),
        extra_args: value["extra_args"]
            .as_array()
            .map(|args| {
                args.iter()
                    .filter_map(|arg| Some(arg.as_str()?.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        custom: value["custom"]
            .as_object()
            .map(|map| map.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_addresses_are_told_from_half_typed_ones() {
        for url in [
            "http://127.0.0.1:7890",
            "socks5://user:pass@proxy.local:1080",
            "HTTPS://proxy.example.com",
            "http://[::1]:8080/",
        ] {
            assert!(proxy_url_valid(url), "{url}");
        }
        for url in [
            "",
            "127.0.0.1:7890",
            "http://",
            "http://127.0.0.1:",
            "http://127.0.0.1:99999",
            "ftp://proxy:21",
            "System",
        ] {
            assert!(!proxy_url_valid(url), "{url}");
        }
    }

    #[test]
    fn plugin_tool_confirmations_parse_cleanly() {
        let parsed = parse(
            r#"{"plugins": {"confirm_tools": {"flux.fluxgram": {"send_message": false, "bad": "no"}, "flux.empty": {"x": 1}}}}"#,
        );
        assert_eq!(
            parsed.confirm_plugin_tools,
            BTreeMap::from([(
                "flux.fluxgram".to_string(),
                BTreeMap::from([("send_message".to_string(), false)]),
            )])
        );
    }
}
