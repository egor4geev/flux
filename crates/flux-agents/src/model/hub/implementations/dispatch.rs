use std::sync::mpsc::Sender;

use flux_agent::AgentIcon;
use flux_plugin::claude_remote::{AgentInfo, RemoteCall, RemoteReply};
use gpui::{App, AppContext, Context, Entity};

use crate::model::hub::{AgentHub, GlobalHub};
use crate::{AgentStore, CliState};

/// Starts the hub: it follows the windows' Claude stores, the country check, the power and the
/// screen lock.
pub fn init(cx: &mut App) {
    let hub = cx.new(AgentHub::new);
    cx.set_global(GlobalHub(hub.clone()));
    cx.observe_new(
        move |store: &mut AgentStore, _, cx: &mut Context<AgentStore>| {
            let sessions = store.sessions().to_vec();
            let store = cx.entity();
            hub.update(cx, |hub, cx| hub.follow(store, &sessions, cx));
        },
    )
    .detach();
}

pub(in crate::model::hub) fn global(cx: &App) -> Option<Entity<AgentHub>> {
    cx.try_global::<GlobalHub>().map(|global| global.0.clone())
}

/// Carries out a plugin's call (the host has checked the permission) and replies.
pub fn handle(plugin: &str, call: RemoteCall, reply: Sender<RemoteReply>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::hub_fake::enabled() {
        return crate::hub_fake::handle(plugin, call, reply, cx);
    }
    match global(cx) {
        Some(hub) => hub.update(cx, |hub, cx| hub.call(plugin, call, reply, cx)),
        None => {
            let _ = reply.send(RemoteReply::Failed("Flux isn't ready".into()));
        }
    }
}

/// Current snapshot of every registered coding agent for `agents` API 0.7.
pub(crate) fn agents_list(cx: &App) -> Vec<AgentInfo> {
    let stores: Vec<Entity<AgentStore>> = global(cx)
        .map(|hub| hub.read(cx).live_stores())
        .unwrap_or_default();
    agents_list_from_stores(&stores, cx)
}

/// Tells the plugins' host which agent is the default one before limits or a country check go
/// out: plugins built for 0.6 hear only its, as Claude's.
pub(in crate::model::hub) fn tell_default_agent(cx: &App) {
    let default = flux_base::agent_registry::default_enabled_factory(cx);
    flux_plugin::claude_remote::set_default_agent(
        default
            .as_ref()
            .map(|factory| factory.descriptor().id.as_str()),
    );
}

pub(in crate::model::hub) fn agents_list_from_stores(
    stores: &[Entity<AgentStore>],
    cx: &App,
) -> Vec<AgentInfo> {
    let default_id = flux_base::agent_registry::default_enabled_factory(cx)
        .map(|f| f.descriptor().id.as_str().to_string());
    flux_base::agent_registry::all_factories(cx)
        .into_iter()
        .map(|factory| {
            let desc = factory.descriptor();
            let id = desc.id.as_str();
            let config = flux_base::settings::agent_config(id, cx);
            let enabled = config.enabled;
            let ready = if stores.is_empty() {
                crate::cached_agent_state(id, config.path.as_deref())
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

pub(in crate::model::hub) fn agent_display_name(agent_id: &str, cx: &App) -> String {
    flux_base::agent_registry::descriptor(agent_id, cx)
        .map(|d| d.name)
        .unwrap_or_else(|| {
            if agent_id.is_empty() {
                "Claude".into()
            } else {
                agent_id.to_string()
            }
        })
}
