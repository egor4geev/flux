use flux_plugin::api::events::Event;
use flux_plugin::api::tools::{ConfirmChoice, Confirmation, ToolImage, ToolOutput as PluginOutput};
use flux_plugin::log::Level;
use flux_plugin::manifest::Manifest;
use gpui::{App, Context, EntityId};

use crate::api::FlowToolReply;
use crate::model::tools::{Calls, ConfirmDecision, Route, RouteOwner, RouteTarget, forget_route};
use crate::{PluginStore, plugin_services};

/// Fails every in-flight call routed to a plugin service that just stopped.
pub(crate) fn service_stopped(plugin: &str, cx: &mut App) {
    let ids: Vec<u64> = cx
        .try_global::<Calls>()
        .map(|calls| {
            calls
                .0
                .iter()
                .filter(|(_, route)| {
                    matches!(route.target, RouteTarget::Service) && *route.plugin == *plugin
                })
                .map(|(&id, _)| id)
                .collect()
        })
        .unwrap_or_default();
    let mut sessions = Vec::new();
    for id in ids {
        let Some(route) = forget_route(id, cx) else {
            continue;
        };
        match route.owner {
            RouteOwner::Flow { reply, .. } => {
                if let Some(reply) = reply {
                    let _ = reply.send(FlowToolReply {
                        output: PluginOutput {
                            text: format!("Plugin \"{plugin}\" service stopped before answering."),
                            error: true,
                            summary: None,
                            detail: None,
                            excerpt: None,
                        },
                        contains_foreign_text: route.foreign_text,
                    });
                }
            }
            RouteOwner::Session(session) => sessions.push(session),
        }
    }
    for session in sessions {
        let plugin_name = plugin.to_string();
        session
            .update(cx, |session, cx| {
                session.end_service_plugin_calls(&plugin_name, cx)
            })
            .ok();
    }
}

/// Fails every in-flight flow call routed to a window plugin that just stopped and clears any
/// keep-awake request held by that plugin.
pub(crate) fn store_plugin_stopped(store_id: EntityId, plugin: &str, cx: &mut App) {
    crate::base::power::set_awake(plugin, flux_plugin::claude_remote::AwakeMode::Off, cx);
    let ids: Vec<u64> = cx
        .try_global::<Calls>()
        .map(|calls| {
            calls
                .0
                .iter()
                .filter(|(_, route)| {
                    matches!(
                        &route.target,
                        RouteTarget::Window { store } if store.entity_id() == store_id
                    ) && matches!(route.owner, RouteOwner::Flow { .. })
                        && *route.plugin == *plugin
                })
                .map(|(&id, _)| id)
                .collect()
        })
        .unwrap_or_default();
    for id in ids {
        if let Some(Route {
            owner: RouteOwner::Flow {
                reply: Some(reply), ..
            },
            foreign_text,
            ..
        }) = forget_route(id, cx)
        {
            let _ = reply.send(FlowToolReply {
                output: PluginOutput {
                    text: format!("Plugin \"{plugin}\" stopped before answering."),
                    error: true,
                    summary: None,
                    detail: None,
                    excerpt: None,
                },
                contains_foreign_text: foreign_text,
            });
        }
    }
}

fn take_matching_route(
    call: u64,
    plugin: &str,
    expected_store: Option<EntityId>,
    cx: &mut App,
) -> Option<Route> {
    let matches = {
        let route = cx.try_global::<Calls>()?.0.get(&call)?;
        *route.plugin == *plugin
            && match (&route.target, expected_store) {
                (RouteTarget::Window { store }, Some(id)) => store.entity_id() == id,
                (RouteTarget::Service, None) => true,
                _ => false,
            }
    };
    if matches {
        forget_route(call, cx)
    } else {
        None
    }
}

/// `tools.respond` / `tools.respond-with-images` from a window instance.
pub(crate) fn respond(
    store: &mut PluginStore,
    plugin: &str,
    call: u64,
    output: PluginOutput,
    images: Vec<ToolImage>,
    cx: &mut Context<PluginStore>,
) {
    let Some(route) = take_matching_route(call, plugin, Some(cx.entity_id()), cx) else {
        return store.log_line(
            plugin,
            Level::Debug,
            &format!("tools.respond({call}): the call is gone"),
        );
    };
    deliver_respond(call, route, output, images, cx);
}

/// `tools.respond` / `tools.respond-with-images` from a service instance (API ≥ 0.8).
pub(crate) fn respond_from_service(
    services: &plugin_services::PluginServices,
    plugin: &str,
    call: u64,
    output: PluginOutput,
    images: Vec<ToolImage>,
    cx: &mut Context<plugin_services::PluginServices>,
) {
    let Some(route) = take_matching_route(call, plugin, None, cx) else {
        return services.log_service_line(
            plugin,
            Level::Debug,
            &format!("tools.respond({call}): the call is gone"),
        );
    };
    deliver_respond(call, route, output, images, cx);
}

fn deliver_respond(
    call: u64,
    route: Route,
    output: PluginOutput,
    images: Vec<ToolImage>,
    cx: &mut App,
) {
    match route.owner {
        RouteOwner::Session(session) => {
            session
                .update(cx, |session, cx| {
                    session.plugin_tool_answered(call, output, images, cx)
                })
                .ok();
        }
        RouteOwner::Flow { reply, .. } => {
            if let Some(reply) = reply {
                let _ = reply.send(FlowToolReply {
                    output,
                    contains_foreign_text: route.foreign_text,
                });
            }
        }
    }
}

fn decide_confirm(
    call: u64,
    plugin: &str,
    expected_store: Option<EntityId>,
    manifest: Option<&Manifest>,
    cx: &App,
) -> ConfirmDecision {
    let Some(route) = cx
        .try_global::<Calls>()
        .and_then(|calls| calls.0.get(&call))
    else {
        return ConfirmDecision::Missing;
    };
    let target_ok = *route.plugin == *plugin
        && match (&route.target, expected_store) {
            (RouteTarget::Window { store }, Some(id)) => store.entity_id() == id,
            (RouteTarget::Service, None) => true,
            _ => false,
        };
    if !target_ok {
        return ConfirmDecision::Missing;
    }
    match &route.owner {
        RouteOwner::Flow { auto_confirm, .. } => {
            if *auto_confirm {
                ConfirmDecision::ReplyNow(ConfirmChoice::Confirmed, "flow auto-confirmed")
            } else {
                ConfirmDecision::ReplyNow(ConfirmChoice::Rejected, "flow denied confirmation")
            }
        }
        RouteOwner::Session(session) => {
            if session
                .upgrade()
                .is_some_and(|session| session.read(cx).is_flow())
            {
                return ConfirmDecision::ReplyNow(
                    ConfirmChoice::Rejected,
                    "blocked in flow session",
                );
            }
            // A tool that always asks (API 0.12) asks whatever the settings' file says.
            let always = manifest
                .and_then(|manifest| manifest.tool(&route.tool))
                .is_some_and(|tool| tool.always_ask);
            if !always && !crate::base::settings::confirm_plugin_tool(plugin, &route.tool, cx) {
                ConfirmDecision::ReplyNow(ConfirmChoice::Confirmed, "auto-confirmed")
            } else {
                ConfirmDecision::ShowCard(session.clone())
            }
        }
    }
}

/// `tools.confirm` from a window instance.
pub(crate) fn confirm(
    store: &mut PluginStore,
    plugin: &str,
    call: u64,
    card: Box<Confirmation>,
    cx: &mut Context<PluginStore>,
) {
    let manifest = store.plugin(plugin).map(|state| &state.entry.manifest);
    match decide_confirm(call, plugin, Some(cx.entity_id()), manifest, cx) {
        ConfirmDecision::Missing => store.log_line(
            plugin,
            Level::Debug,
            &format!("tools.confirm({call}): the call is gone"),
        ),
        ConfirmDecision::ReplyNow(choice, note) => {
            store.log_line(
                plugin,
                Level::Debug,
                &format!("tools.confirm({call}): {note}"),
            );
            store.send_to(plugin, Event::ToolConfirmed((call, choice)));
        }
        ConfirmDecision::ShowCard(session) => {
            session
                .update(cx, |session, cx| session.show_plugin_card(call, *card, cx))
                .ok();
        }
    }
}

/// `tools.confirm` from a service instance (API ≥ 0.8).
pub(crate) fn confirm_from_service(
    services: &plugin_services::PluginServices,
    plugin: &str,
    call: u64,
    card: Box<Confirmation>,
    cx: &mut Context<plugin_services::PluginServices>,
) {
    let manifest = services.entry(plugin).map(|entry| &entry.manifest);
    match decide_confirm(call, plugin, None, manifest, cx) {
        ConfirmDecision::Missing => services.log_service_line(
            plugin,
            Level::Debug,
            &format!("tools.confirm({call}): the call is gone"),
        ),
        ConfirmDecision::ReplyNow(choice, note) => {
            services.log_service_line(
                plugin,
                Level::Debug,
                &format!("tools.confirm({call}): {note}"),
            );
            services.send_to_running(plugin, Event::ToolConfirmed((call, choice)));
        }
        ConfirmDecision::ShowCard(session) => {
            session
                .update(cx, |session, cx| session.show_plugin_card(call, *card, cx))
                .ok();
        }
    }
}
