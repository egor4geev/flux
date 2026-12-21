use std::collections::HashMap;
use std::rc::Rc;

use flux_flow::{
    ApprovalMode, EventScope, EventSource, Flow, MediaAttachment, NodeKind, TriggerEvent,
};
use flux_plugin::automation::{self as plugin_auto, EmittedTrigger, TriggerSource, TriggerSub};
use gpui::App;

use crate::agents::api::AgentPluginHost;
use crate::flows::model::service::plugin_entry;
use crate::workspace::Workspace;

pub(in crate::flows::model::service) fn sync_plugin_subscriptions(
    subs: &[flux_flow::TriggerSubscription],
    cx: &mut App,
) {
    let mut by_plugin: HashMap<String, Vec<TriggerSub>> = HashMap::new();
    for sub in subs {
        by_plugin
            .entry(sub.plugin_id.clone())
            .or_default()
            .push(TriggerSub {
                trigger_id: sub.trigger_id.clone(),
                settings: sub.settings.to_string(),
            });
    }
    let trigger_plugins: Vec<String> = by_plugin.keys().cloned().collect();
    plugin_auto::set_subscriptions(by_plugin);

    // Ensure every service-role trigger source (e.g. `flux.fluxgram`) is started even if Flux
    // currently has only the Start Screen open.
    for plugin_id in trigger_plugins {
        let _ = crate::plugins::plugin_services::ensure_started(&plugin_id, cx);
    }
}

pub(crate) fn find_plugin_store_for_cwd(
    cwd: &std::path::Path,
    cx: &App,
) -> Option<Rc<dyn AgentPluginHost>> {
    let mut fallback = None;
    for window in cx.active_window().into_iter().chain(cx.windows()) {
        if let Some(window) = window.downcast::<Workspace>()
            && let Ok(workspace) = window.read(cx)
        {
            if workspace.root() == Some(cwd) {
                return Some(crate::plugins::tools::plugin_host(Some(
                    workspace.plugins.downgrade(),
                )));
            }
            if fallback.is_none() {
                fallback = Some(workspace.plugins.downgrade());
            }
        }
    }
    Some(crate::plugins::tools::plugin_host(fallback))
}

/// Defense-in-depth check that `plugin` declares `permissions.automations = true`.
pub(in crate::flows::model::service) fn plugin_has_automations_permission(
    plugin: &str,
    cx: &App,
) -> bool {
    if let Some(entry) = crate::plugins::plugin_services::service_entry(plugin, cx) {
        return entry.manifest.permissions.automations;
    }
    for window in cx.windows() {
        if let Some(window) = window.downcast::<Workspace>()
            && let Ok(workspace) = window.read(cx)
            && let Some(state) = workspace.plugins.read(cx).plugin(plugin)
        {
            return state.entry.manifest.permissions.automations;
        }
    }
    false
}

/// Returns `true` if `flow` contains any node configured for `ApprovalMode::FullAutonomy`.
pub(in crate::flows::model::service) fn flow_uses_full_autonomy(flow: &Flow) -> bool {
    flow.nodes.iter().any(|node| match &node.kind {
        NodeKind::Approval(cfg) => cfg.mode == ApprovalMode::FullAutonomy,
        NodeKind::PluginAction(cfg) => cfg.approval == ApprovalMode::FullAutonomy,
        _ => false,
    })
}

pub(in crate::flows::model::service) fn to_flow_event(trigger: EmittedTrigger) -> TriggerEvent {
    TriggerEvent {
        event_id: trigger.event_id,
        plugin_id: trigger.plugin_id,
        trigger_id: trigger.trigger_id,
        created_at_unix: trigger.created_at_unix,
        source: match trigger.source {
            TriggerSource::Author => EventSource::Author,
            TriggerSource::OtherPerson => EventSource::OtherPerson,
            TriggerSource::System => EventSource::System,
        },
        is_self_echo: trigger.self_echo,
        origin_target: trigger.origin_target,
        label: trigger.label,
        payload: trigger.payload,
        scope: match trigger.scope {
            plugin_auto::EventScope::Open => EventScope::Open,
            plugin_auto::EventScope::Bound => EventScope::Bound,
            plugin_auto::EventScope::Private => EventScope::Private,
        },
        attachments: trigger
            .attachments
            .into_iter()
            .map(|att| MediaAttachment {
                media_type: att.media_type,
                data: att.data,
                caption: att.caption,
            })
            .collect(),
    }
}

/// The targets `flow` binds, by plugin (API 0.9): the grants of its tool calls. A plugin's
/// trigger target fields come from its manifest (`target-field`), running or not.
pub(crate) fn flow_grants(
    flow: &Flow,
    cx: &App,
) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut plugins: Vec<&str> = flow
        .nodes
        .iter()
        .filter_map(|node| match &node.kind {
            NodeKind::Trigger(cfg) => Some(cfg.plugin_id.as_str()),
            NodeKind::PluginAction(cfg) => Some(cfg.plugin_id.as_str()),
            _ => None,
        })
        .collect();
    plugins.sort_unstable();
    plugins.dedup();
    let mut grants = std::collections::BTreeMap::new();
    for plugin in plugins {
        let fields: Vec<String> = plugin_entry(plugin, cx)
            .map(|entry| {
                entry
                    .manifest
                    .triggers
                    .iter()
                    .filter_map(|t| t.target_field.clone())
                    .collect()
            })
            .unwrap_or_default();
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        let bound = flow.bound_targets(plugin, &fields);
        if !bound.is_empty() {
            grants.insert(plugin.to_string(), bound);
        }
    }
    grants
}
