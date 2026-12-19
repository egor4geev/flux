//! The plugins' settings: on or off, under development, their values and confirmations.

use std::path::{Path, PathBuf};

use gpui::App;
use serde_json::Value;

use crate::base::model::settings::{Settings, save};

pub fn plugin_enabled(id: &str, cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_none_or(|settings| !settings.disabled_plugins.contains(id))
}

pub fn set_plugin_enabled(id: &str, on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    if on {
        settings.disabled_plugins.remove(id);
    } else {
        settings.disabled_plugins.insert(id.to_string());
    }
    save(settings);
}

pub fn dev_plugins(cx: &App) -> Vec<PathBuf> {
    cx.try_global::<Settings>()
        .map(|settings| settings.dev_plugins.clone())
        .unwrap_or_default()
}

pub fn add_dev_plugin(dir: PathBuf, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    if !settings.dev_plugins.contains(&dir) {
        settings.dev_plugins.push(dir);
        save(settings);
    }
}

pub fn remove_dev_plugin(dir: &Path, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.dev_plugins.retain(|known| known != dir);
    save(settings);
}

/// The values the user gave a plugin's settings, by key (the rest are the manifest's defaults).
pub fn plugin_values(id: &str, cx: &App) -> serde_json::Map<String, Value> {
    cx.try_global::<Settings>()
        .and_then(|settings| settings.plugin_values.get(id).cloned())
        .unwrap_or_default()
}

/// Sets a plugin's setting; `None` — back to the manifest's default.
pub fn set_plugin_value(id: &str, key: &str, value: Option<Value>, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    let values = settings.plugin_values.entry(id.to_string()).or_default();
    match value {
        Some(value) => {
            values.insert(key.to_string(), value);
        }
        None => {
            values.remove(key);
        }
    }
    if values.is_empty() {
        settings.plugin_values.remove(id);
    }
    save(settings);
}

/// Whether Flux asks the user to confirm a plugin's `write` agent tool before it runs; defaults
/// to `true` (show the confirmation card in the chat).
pub fn confirm_plugin_tool(plugin: &str, tool: &str, cx: &App) -> bool {
    cx.try_global::<Settings>()
        .and_then(|settings| settings.confirm_plugin_tools.get(plugin))
        .and_then(|tools| tools.get(tool))
        .copied()
        .unwrap_or(true)
}

/// Sets whether Flux asks before running `tool` of `plugin`; `true` is the default and clears the
/// override from `settings.json`.
pub fn set_confirm_plugin_tool(plugin: &str, tool: &str, confirm: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    if confirm {
        if let Some(tools) = settings.confirm_plugin_tools.get_mut(plugin) {
            tools.remove(tool);
            if tools.is_empty() {
                settings.confirm_plugin_tools.remove(plugin);
            }
        }
    } else {
        settings
            .confirm_plugin_tools
            .entry(plugin.to_string())
            .or_default()
            .insert(tool.to_string(), false);
    }
    save(settings);
}

/// Whether Flux looks for plugin updates when it starts.
pub fn check_plugin_updates(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_none_or(|settings| settings.check_plugin_updates)
}

pub fn set_check_plugin_updates(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.check_plugin_updates = on;
    save(settings);
}
