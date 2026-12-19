use std::sync::mpsc::Sender;

use flux_agent::AgentIcon;
use flux_plugin::claude_remote::{AgentInfo, AwakeMode, RemoteCall, RemoteReply};
use gpui::{App, AppContext, Context, Entity};

use crate::agents::model::hub::{ClaudeHub, GlobalHub};
use crate::agents::{ClaudeStore, CliState};
use crate::plugins::{PluginStore, PluginStoreEvent};

/// Starts the hub: it follows the windows' Claude stores, the country check, the power and the
/// screen lock.
pub(crate) fn init(cx: &mut App) {
    let hub = cx.new(ClaudeHub::new);
    cx.set_global(GlobalHub(hub.clone()));
    cx.observe_new({
        let hub = hub.clone();
        move |_: &mut ClaudeStore, _, cx: &mut Context<ClaudeStore>| {
            let store = cx.entity();
            hub.update(cx, |hub, cx| hub.follow(store, cx));
        }
    })
    .detach();
    // A plugin that stops (turned off, removed, failed) no longer keeps the computer awake.
    cx.observe_new(
        move |_: &mut PluginStore, _, cx: &mut Context<PluginStore>| {
            let plugins = cx.entity();
            hub.update(cx, |_, cx| {
                cx.subscribe(&plugins, |_, _, event: &PluginStoreEvent, cx| {
                    if let PluginStoreEvent::PluginStopped(plugin) = event {
                        crate::app::power::set_awake(plugin, AwakeMode::Off, cx);
                    }
                })
                .detach()
            });
        },
    )
    .detach();
    crate::app::power::init(cx);
}

pub(in crate::agents::model::hub) fn global(cx: &App) -> Option<Entity<ClaudeHub>> {
    cx.try_global::<GlobalHub>().map(|global| global.0.clone())
}

/// Carries out a plugin's call (the host has checked the permission) and replies.
pub(crate) fn handle(plugin: &str, call: RemoteCall, reply: Sender<RemoteReply>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::agents::hub_fake::enabled() {
        return crate::agents::hub_fake::handle(plugin, call, reply, cx);
    }
    match global(cx) {
        Some(hub) => hub.update(cx, |hub, cx| hub.call(plugin, call, reply, cx)),
        None => {
            let _ = reply.send(RemoteReply::Failed("Flux isn't ready".into()));
        }
    }
}

/// Current snapshot of every registered coding agent for `agents` API 0.7.
pub(in crate::agents) fn agents_list(cx: &App) -> Vec<AgentInfo> {
    let stores: Vec<Entity<ClaudeStore>> = global(cx)
        .map(|hub| hub.read(cx).live_stores())
        .unwrap_or_default();
    agents_list_from_stores(&stores, cx)
}

/// Tells the plugins' host which agent is the default one before limits or a country check go
/// out: plugins built for 0.6 hear only its, as Claude's.
pub(in crate::agents::model::hub) fn tell_default_agent(cx: &App) {
    let default = crate::base::agent_registry::default_enabled_factory(cx);
    flux_plugin::claude_remote::set_default_agent(
        default
            .as_ref()
            .map(|factory| factory.descriptor().id.as_str()),
    );
}

pub(in crate::agents::model::hub) fn agents_list_from_stores(
    stores: &[Entity<ClaudeStore>],
    cx: &App,
) -> Vec<AgentInfo> {
    let default_id = crate::base::agent_registry::default_enabled_factory(cx)
        .map(|f| f.descriptor().id.as_str().to_string());
    crate::base::agent_registry::all_factories(cx)
        .into_iter()
        .map(|factory| {
            let desc = factory.descriptor();
            let id = desc.id.as_str();
            let config = crate::base::settings::agent_config(id, cx);
            let enabled = config.enabled;
            let ready = if stores.is_empty() {
                crate::agents::cached_agent_state(id, config.path.as_deref())
                    .is_some_and(|s| matches!(s.cli, CliState::Ready { .. }))
            } else {
                stores.iter().any(|store| store.read(cx).is_agent_ready(id))
            };
            AgentInfo {
                id: id.to_string(),
                name: desc.name.clone(),
                full_name: desc.full_name.clone(),
                icon: agent_icon_str(&desc.icon).to_string(),
                enabled,
                ready,
                is_default: default_id.as_deref() == Some(id),
                supports_limits: factory.capabilities().rate_limits,
            }
        })
        .collect()
}

fn agent_icon_str(icon: &AgentIcon) -> &str {
    match icon {
        AgentIcon::Claude => "claude",
        AgentIcon::ChatGpt => "chatgpt",
        AgentIcon::Gemini => "gemini",
        AgentIcon::Custom(name) => name.as_str(),
    }
}

pub(in crate::agents::model::hub) fn agent_display_name(agent_id: &str, cx: &App) -> String {
    crate::base::agent_registry::descriptor(agent_id, cx)
        .map(|d| d.name)
        .unwrap_or_else(|| {
            if agent_id.is_empty() {
                "Claude".into()
            } else {
                agent_id.to_string()
            }
        })
}
