use std::collections::HashSet;
use std::sync::Arc;

use flux_agent::mcp::{self, ToolSpec};
use flux_plugin::log::Level;
use gpui::App;
use serde_json::{Value, json};

use crate::i18n::trn;
use crate::plugins::api::{FlowToolFilter, PluginTool};
use crate::plugins::model::tools::ToolSource;
use crate::plugins::{PluginStatus, PluginStore, plugin_services};

// --- The tools a session lists ---

/// The tools of the plugins running (or starting) in the window and API ≥ 0.8 tool services, with
/// their specs: names unique among the plugins and apart from `taken`; a schema that can't be read
/// is logged and replaced by "any object".
pub(in crate::plugins::model::tools) fn list(
    store: Option<&PluginStore>,
    flow_filter: Option<&FlowToolFilter>,
    taken: &[String],
    cx: &App,
) -> (Vec<PluginTool>, Vec<ToolSpec>) {
    let mut sources: Vec<ToolSource> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if let Some(store) = store {
        for plugin in store.plugins() {
            if matches!(
                plugin.status,
                PluginStatus::Running | PluginStatus::Starting
            ) && plugin.entry.manifest.wasm.is_some()
                && !plugin.entry.manifest.tools.is_empty()
            {
                let use_service = plugin.entry.manifest.supports_service_tools()
                    && plugin_services::service_entry(plugin.id(), cx).is_some();
                seen.insert(plugin.id().to_string());
                sources.push(ToolSource {
                    entry: plugin.entry.clone(),
                    use_service,
                });
            }
        }
    }
    for entry in plugin_services::running_tool_services(cx) {
        if seen.insert(entry.id().to_string()) {
            sources.push(ToolSource {
                entry,
                use_service: true,
            });
        }
    }
    let ids: Vec<&str> = sources.iter().map(|src| src.entry.id()).collect();
    let prefixes = prefixes(&ids);
    let mut names: Vec<String> = taken.to_vec();
    let (mut tools, mut specs) = (Vec::new(), Vec::new());
    let lang = crate::i18n::lang_code();
    for (source, prefix) in sources.iter().zip(prefixes) {
        let entry = &source.entry;
        let manifest = &entry.manifest;
        let icon = manifest
            .icon
            .as_deref()
            .map(|file| crate::base::icons::plugin_asset(entry.id(), file));
        let plugin_name = entry.translate(lang, &manifest.name).to_string();
        for spec in &manifest.tools {
            if let Some(filter) = flow_filter {
                if spec.write && !filter.allow_write_tools {
                    continue;
                }
                if let Some((origin_plugin, _)) = &filter.pinned_origin
                    && (entry.id() != origin_plugin || spec.target_arg.is_none())
                {
                    continue;
                }
            }
            let name = server_name(&prefix, &spec.name);
            if names.contains(&name) {
                let message = format!(
                    "The tool {} isn't offered to Claude: its name {name} is taken",
                    spec.name
                );
                if let Some(store) = store
                    && store.plugin(entry.id()).is_some()
                {
                    store.log_line(entry.id(), Level::Warn, &message);
                } else {
                    plugin_services::log_line(entry.id(), Level::Warn, &message, cx);
                }
                continue;
            }
            let file = spec.schema.as_deref();
            let schema = match parse_schema(file.map(|file| entry.files.read(file))) {
                Ok(schema) => schema,
                Err(error) => {
                    let message = format!(
                        "The schema of the tool {} ({}): {error}; Claude may pass any object",
                        spec.name,
                        file.unwrap_or_default()
                    );
                    if let Some(store) = store
                        && store.plugin(entry.id()).is_some()
                    {
                        store.log_line(entry.id(), Level::Warn, &message);
                    } else {
                        plugin_services::log_line(entry.id(), Level::Warn, &message, cx);
                    }
                    json!({ "type": "object" })
                }
            };
            names.push(name.clone());
            specs.push(ToolSpec {
                name: name.clone(),
                title: spec.title.clone(),
                description: spec.description.clone(),
                input_schema: schema,
                read_only: !spec.write,
                self_confirm: spec.write,
            });
            tools.push(PluginTool {
                name,
                plugin: Arc::from(entry.id()),
                tool: spec.name.clone(),
                title: crate::agents::actions::substitute_agent(
                    entry.translate(lang, &spec.title),
                    cx,
                )
                .into(),
                plugin_name: plugin_name.clone().into(),
                icon: icon.clone(),
                write: spec.write,
                target_arg: spec.target_arg.clone(),
                foreign_text: spec.is_foreign_text(),
                use_service: source.use_service,
            });
        }
    }
    (tools, specs)
}

/// Each plugin's prefix: the last part of its id in `[a-z0-9_]` (`flux.fluxgram` → `fluxgram`),
/// unique among them (a number after a repeated one).
fn prefixes(ids: &[&str]) -> Vec<String> {
    let mut taken: Vec<String> = Vec::new();
    for id in ids {
        let last = id.rsplit('.').next().unwrap_or(id);
        let mut base: String = last
            .chars()
            .map(|c| match c.to_ascii_lowercase() {
                c @ ('a'..='z' | '0'..='9') => c,
                _ => '_',
            })
            .collect();
        base = base.trim_matches('_').to_string();
        if base.is_empty() {
            base = "plugin".into();
        }
        let mut prefix = base.clone();
        let mut n = 2;
        while taken.contains(&prefix) {
            prefix = format!("{base}{n}");
            n += 1;
        }
        taken.push(prefix);
    }
    taken
}

/// A tool's name in the server: `<prefix>_<name>`, the prefix cut so that Claude's whole name
/// (`mcp__flux__…`) stays within the API's limit.
fn server_name(prefix: &str, tool: &str) -> String {
    let room = mcp::MAX_TOOL_NAME - mcp::claude_tool_name("").len();
    let keep = room.saturating_sub(tool.len() + 1).max(1);
    let prefix: String = prefix.chars().take(keep).collect();
    format!("{prefix}_{tool}")
}

/// The arguments' schema from the plugin's file (`None` — the manifest names none: no arguments):
/// a JSON schema of an object, as the MCP wants; `Err` — why it isn't one.
fn parse_schema(file: Option<Option<std::borrow::Cow<'static, [u8]>>>) -> Result<Value, String> {
    let Some(file) = file else {
        return Ok(json!({ "type": "object", "properties": {} }));
    };
    let Some(bytes) = file else {
        return Err("the file can't be read".into());
    };
    let schema: Value = serde_json::from_slice(&bytes).map_err(|err| format!("not JSON: {err}"))?;
    match schema.get("type").and_then(Value::as_str) {
        Some("object") => Ok(schema),
        Some(other) => Err(format!("its type is {other}, not object")),
        None if schema.is_object() => Err("it has no \"type\": \"object\"".into()),
        None => Err("not a JSON object".into()),
    }
}

/// The group of a plugin's steps in the chat: "FluxGram · 3 steps".
pub(crate) fn group_title(plugin_name: &str, steps: usize) -> String {
    format!("{plugin_name} · {}", trn(steps, "{n} step", "{n} steps"))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::borrow::Cow;

    #[test]
    fn prefixes_come_from_the_ids_and_stay_apart() {
        assert_eq!(
            prefixes(&[
                "flux.fluxgram",
                "acme.issue-tracker",
                "other.fluxgram",
                "x.--"
            ]),
            vec!["fluxgram", "issue_tracker", "fluxgram2", "plugin"]
        );
    }

    #[test]
    fn names_fit_the_limit() {
        assert_eq!(server_name("fluxgram", "read_chat"), "fluxgram_read_chat");
        let long_tool = "a".repeat(40);
        let name = server_name("a_very_long_plugin_prefix", &long_tool);
        assert!(mcp::claude_tool_name(&name).len() <= mcp::MAX_TOOL_NAME);
        assert!(name.ends_with(&format!("_{long_tool}")));
        assert_eq!(&name[..12], "a_very_long_");
    }

    #[test]
    fn a_bad_schema_falls_back() {
        let read = |text: &'static str| Some(Some(Cow::Borrowed(text.as_bytes())));
        assert_eq!(
            parse_schema(read(
                r#"{"type":"object","properties":{"text":{"type":"string"}}}"#
            ))
            .unwrap()["properties"]["text"]["type"],
            "string"
        );
        assert_eq!(
            parse_schema(None).unwrap(),
            json!({ "type": "object", "properties": {} })
        );
        assert!(parse_schema(Some(None)).is_err());
        assert!(parse_schema(read("not json")).is_err());
        assert!(parse_schema(read(r#"{"type":"string"}"#)).is_err());
        assert!(parse_schema(read(r#"[1, 2]"#)).is_err());
    }
}
