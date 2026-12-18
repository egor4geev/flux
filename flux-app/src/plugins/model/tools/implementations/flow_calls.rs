use std::sync::Arc;
use std::sync::mpsc::Sender;

use flux_plugin::api::events::Event;
use flux_plugin::api::tools::ToolCall;
use flux_plugin::registry::PluginEntry;
use gpui::{App, WeakEntity};
use serde_json::Value;

use crate::plugins::api::{FlowToolFilter, FlowToolReply, PluginTool};
use crate::plugins::model::tools::{
    Calls, Route, RouteOwner, RouteTarget, forget_route, next_id, send_target,
};
use crate::plugins::{PluginStatus, PluginStore, plugin_services};
use crate::workspace::Workspace;

pub(in crate::plugins::model::tools) fn check_filter(
    tool: &PluginTool,
    input: &Value,
    filter: &FlowToolFilter,
) -> Result<(), String> {
    if tool.write && !filter.allow_write_tools {
        return Err(
            "Write plugin tools are blocked in flow sessions; use a PluginAction node instead."
                .into(),
        );
    }
    if let Some((origin_plugin, origin_target)) = &filter.pinned_origin {
        if *tool.plugin != *origin_plugin {
            return Err(format!(
                "Cross-plugin tool call to \"{}\" is blocked while pinned to \"{}\".",
                tool.plugin, origin_plugin
            ));
        }
        let Some(target_arg) = tool.target_arg.as_deref() else {
            return Err(format!(
                "Broad tool \"{}\" without target-arg is blocked in a tainted flow session.",
                tool.tool
            ));
        };
        let actual = input.get(target_arg).and_then(Value::as_str);
        if actual != Some(origin_target.as_str()) {
            return Err(format!(
                "Tool \"{}\" argument \"{}\" ({actual:?}) does not match trigger target ({origin_target:?}).",
                tool.tool, target_arg
            ));
        }
    }
    Ok(())
}

/// Starts a direct `PluginAction` tool call from `flux-flow`.
/// Routes to `PluginServices` only when `manifest.supports_service_tools()`, otherwise to a
/// running window's `PluginStore`.
/// Whether the plugin runs (with its program) in the window's `store`.
pub(in crate::plugins::model::tools) fn runs_plugin(
    store: &WeakEntity<PluginStore>,
    plugin: &str,
    cx: &App,
) -> bool {
    store.upgrade().is_some_and(|store| {
        store.read(cx).plugin(plugin).is_some_and(|plugin| {
            plugin.status == PluginStatus::Running && plugin.entry.manifest.wasm.is_some()
        })
    })
}

/// The store of a window where the plugin runs, the active window first.
pub(crate) fn window_running(plugin: &str, cx: &App) -> Option<WeakEntity<PluginStore>> {
    cx.active_window()
        .into_iter()
        .chain(cx.windows())
        .filter_map(|window| window.downcast::<Workspace>())
        .filter_map(|window| window.read(cx).ok())
        .map(|workspace| workspace.plugins.downgrade())
        .find(|store| runs_plugin(store, plugin, cx))
}

/// `grants` — the targets the calling flow binds on this plugin (API 0.9, `tools.call-grants`).
pub(crate) fn start_flow_call(
    plugin_id: &str,
    tool_name: &str,
    arguments: Value,
    auto_confirm: bool,
    grants: Vec<String>,
    reply: Sender<FlowToolReply>,
    cx: &mut App,
) -> Result<u64, String> {
    let (target, entry) = if let Some(entry) = plugin_services::service_entry(plugin_id, cx)
        && entry.manifest.supports_service_tools()
    {
        (RouteTarget::Service, entry)
    } else {
        let mut found: Option<(WeakEntity<PluginStore>, Arc<PluginEntry>)> = None;
        for window in cx.active_window().into_iter().chain(cx.windows()) {
            if let Some(window) = window.downcast::<Workspace>()
                && let Ok(workspace) = window.read(cx)
            {
                let store = workspace.plugins.clone();
                if let Some(plugin) = store.read(cx).plugin(plugin_id)
                    && plugin.status == PluginStatus::Running
                    && plugin.entry.manifest.wasm.is_some()
                {
                    found = Some((store.downgrade(), plugin.entry.clone()));
                    break;
                }
            }
        }
        let Some((store, entry)) = found else {
            return Err(format!(
                "Plugin \"{plugin_id}\" is not running (enable it or open a project window)."
            ));
        };
        (RouteTarget::Window { store }, entry)
    };
    let Some(spec) = entry.manifest.tool(tool_name) else {
        return Err(format!(
            "Plugin \"{plugin_id}\" does not declare tool \"{tool_name}\"."
        ));
    };
    let foreign_text = spec.is_foreign_text();
    let id = next_id();
    flux_plugin::automation::set_call_grants(plugin_id, id, grants);
    cx.default_global::<Calls>().0.insert(
        id,
        Route {
            target: target.clone(),
            owner: RouteOwner::Flow {
                auto_confirm,
                reply: Some(reply),
            },
            plugin: Arc::from(plugin_id),
            tool: tool_name.to_string(),
            foreign_text,
        },
    );
    let event = Event::ToolCalled(ToolCall {
        id,
        tool: tool_name.to_string(),
        arguments: arguments.to_string(),
    });
    send_target(&target, plugin_id, event, cx);
    Ok(id)
}

/// Cancels an in-flight `PluginAction` tool call (timeout, kill switch, or shutdown).
pub(crate) fn cancel_flow_call(call: u64, cx: &mut App) {
    if let Some(route) = forget_route(call, cx) {
        send_target(&route.target, &route.plugin, Event::ToolCancelled(call), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flow_tool_filter_blocks_writes_broad_tools_and_wrong_targets() {
        let filter = FlowToolFilter {
            private: false,
            grants: Default::default(),
            allow_write_tools: false,
            pinned_origin: Some(("flux.fluxgram".into(), "acc1:42".into())),
        };
        let make = |plugin: &str, tool: &str, write: bool, target_arg: Option<&str>| PluginTool {
            name: format!("p_{tool}"),
            plugin: Arc::from(plugin),
            tool: tool.into(),
            title: tool.to_string().into(),
            plugin_name: plugin.to_string().into(),
            icon: None,
            write,
            target_arg: target_arg.map(str::to_string),
            foreign_text: !write,
            use_service: true,
        };
        // Write tool is always blocked in flow sessions.
        assert!(
            check_filter(
                &make("flux.fluxgram", "send_message", true, Some("chat")),
                &json!({"chat": "acc1:42", "text": "hi"}),
                &filter,
            )
            .is_err()
        );
        // Broad listing tool without target-arg is blocked when pinned.
        assert!(
            check_filter(
                &make("flux.fluxgram", "chats", false, None),
                &json!({}),
                &filter,
            )
            .is_err()
        );
        // Cross-plugin read is blocked when pinned.
        assert!(
            check_filter(
                &make("flux.yandex", "get_task", false, Some("key")),
                &json!({"key": "acc1:42"}),
                &filter,
            )
            .is_err()
        );
        // Same plugin, different target (or different account!) is blocked.
        assert!(
            check_filter(
                &make("flux.fluxgram", "read_chat", false, Some("chat")),
                &json!({"chat": "acc2:42"}),
                &filter,
            )
            .is_err()
        );
        // Exact same plugin & exact target is allowed.
        assert!(
            check_filter(
                &make("flux.fluxgram", "read_chat", false, Some("chat")),
                &json!({"chat": "acc1:42"}),
                &filter,
            )
            .is_ok()
        );
    }
}
