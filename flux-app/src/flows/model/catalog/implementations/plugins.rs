use std::collections::HashSet;
use std::sync::Arc;

use flux_flow::model::DEFAULT_PROTECTED_BRANCHES;
use flux_plugin::registry::PluginEntry;
use gpui::App;

use crate::flows::model::catalog::{
    PluginTriggerChoice, TriggerTarget, parse_json_schema_properties,
};
use crate::i18n::{self, tr};

/// The approval card's target and channel of a new action block of `plugin_id` whose tool's
/// target argument is `target_arg`: the trigger's target.
pub(crate) fn default_action_templates(
    plugin_id: &str,
    target_arg: Option<&str>,
) -> (Option<String>, Option<String>) {
    match (plugin_id, target_arg) {
        ("flux.fluxgram", Some("chat")) => (
            Some("{{trigger.chat}}".to_string()),
            Some("FluxGram · {{trigger.chat_title}}".to_string()),
        ),
        ("flux.yandex", Some("key")) => (
            Some("{{trigger.key}}".to_string()),
            Some(format!("{} · {{{{trigger.key}}}}", tr("Yandex Tracker"))),
        ),
        (_, Some(field)) => (Some(format!("{{{{trigger.{field}}}}}")), None),
        _ => (None, None),
    }
}

pub(in crate::flows::model::catalog) fn default_protected() -> Vec<String> {
    DEFAULT_PROTECTED_BRANCHES
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// Collects every currently enabled plugin entry from `FlowsModel`'s window-independent plugin
/// registry cache and running background services (never queries `cx.windows()`, which skips the
/// active window during GPUI event dispatch).
pub(crate) fn installed_plugin_entries(cx: &App) -> Vec<Arc<PluginEntry>> {
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    if let Some(model) = crate::flows::service::global(cx) {
        for entry in model.read(cx).plugin_entries() {
            if seen.insert(entry.id().to_string()) {
                entries.push(Arc::clone(entry));
            }
        }
    }
    for entry in crate::plugins::plugin_services::running_tool_services(cx) {
        if seen.insert(entry.id().to_string()) {
            entries.push(entry);
        }
    }
    entries
}

/// Resolves a human-readable localized display name for any plugin ID (built-in or third-party).
pub(crate) fn plugin_display_name(plugin_id: &str, cx: &App) -> String {
    match plugin_id {
        "flux.fluxgram" => "FluxGram".to_string(),
        "flux.yandex" => tr("Yandex Tracker").to_string(),
        "flux.remote" => "Flux Remote".to_string(),
        "flux.timer" => tr("Schedule").to_string(),
        other => {
            let lang = i18n::lang_code();
            for entry in installed_plugin_entries(cx) {
                if entry.id() == other {
                    let name = entry.translate(lang, &entry.manifest.name);
                    if !name.trim().is_empty() {
                        return name.to_string();
                    }
                }
            }
            if !other.trim().is_empty() {
                other.to_string()
            } else {
                tr("Plugin").to_string()
            }
        }
    }
}

/// Lists trigger choices declared by `plugin_id` in installed plugins (with localized titles).
pub(crate) fn plugin_trigger_choices(plugin_id: &str, cx: &App) -> Vec<PluginTriggerChoice> {
    let lang = i18n::lang_code();
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id && !entry.manifest.triggers.is_empty() {
            return entry
                .manifest
                .triggers
                .iter()
                .map(|trig| PluginTriggerChoice {
                    id: trig.id.clone(),
                    title: entry.translate(lang, &trig.title).to_string(),
                    description: entry.translate(lang, &trig.description).to_string(),
                })
                .collect();
        }
    }
    Vec::new()
}

/// The target of `plugin_id`'s trigger `trigger_id`, when its manifest declares `target-field`.
pub(crate) fn trigger_target(plugin_id: &str, trigger_id: &str, cx: &App) -> Option<TriggerTarget> {
    let lang = i18n::lang_code();
    let entry = installed_plugin_entries(cx)
        .into_iter()
        .find(|e| e.id() == plugin_id)?;
    let trig = entry.manifest.trigger(trigger_id)?;
    let field = trig.target_field.clone()?;
    let title = trig
        .target_title
        .as_deref()
        .map(|t| entry.translate(lang, t).to_string())
        .unwrap_or_else(|| field.clone());
    Some(TriggerTarget { field, title })
}

/// The target argument of `plugin_id`'s tool `tool_name` (`target-arg`) and its label: the schema
/// property's `title` translated by the plugin, else the plugin's trigger target title, else the
/// argument's name.
pub(crate) fn tool_target_arg(plugin_id: &str, tool_name: &str, cx: &App) -> Option<TriggerTarget> {
    let lang = i18n::lang_code();
    let entry = installed_plugin_entries(cx)
        .into_iter()
        .find(|e| e.id() == plugin_id)?;
    let tool = entry.manifest.tools.iter().find(|t| t.name == tool_name)?;
    let field = tool.target_arg.clone()?;
    let schema_title = tool
        .schema
        .as_deref()
        .and_then(|p| entry.files.read(p))
        .map(|bytes| parse_json_schema_properties(&bytes))
        .and_then(|props| props.into_iter().find(|p| p.name == field))
        .map(|p| p.title)
        .filter(|t| !t.trim().is_empty());
    let title = schema_title
        .or_else(|| {
            entry
                .manifest
                .triggers
                .iter()
                .find_map(|t| t.target_title.clone())
        })
        .map(|t| entry.translate(lang, &t).to_string())
        .unwrap_or_else(|| field.clone());
    Some(TriggerTarget { field, title })
}
