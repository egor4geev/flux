//! Window-specific effects installed before the first workspace opens.
use std::path::{Path, PathBuf};

use gpui::{App, Context, Entity, SharedString, WeakEntity};

use crate::agents::AgentStore;
use crate::agents::api::HubHost;
use crate::agents::session::AgentSession;
use crate::base::notifications::Notification;
use crate::flows::api::FlowWorkspaceHost;
use crate::plugins::PluginStore;
use crate::workspace::{Workspace, open_project_window_in_background, project_window};

fn show_zoom(message: SharedString, cx: &mut App) {
    // A scenario's window never comes in front: the last one opened.
    let front = cx
        .active_window()
        .or_else(|| cx.windows().last().copied())
        .and_then(|handle| handle.downcast::<Workspace>());

    cx.defer(move |cx| {
        if let Some(handle) = front {
            handle
                .update(cx, |workspace, _, cx| workspace.show_message(message, cx))
                .ok();
        }
    });
}

pub(crate) fn init_zoom(cx: &mut App) {
    crate::base::ui_scale::init(show_zoom, cx);
}

pub(crate) fn init_guard(cx: &mut App) {
    let guard = crate::base::region_guard::init(cx);
    cx.observe_new(move |_: &mut Workspace, _, cx: &mut Context<Workspace>| {
        cx.observe(&guard, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&guard, |workspace, _, event, cx| {
            if let Some((name, card)) = crate::agents::region_status::event_notification(event, cx)
            {
                // Only this agent's earlier notice goes: another blocked agent's stays.
                workspace.dismiss_notifications_where(
                    |existing| crate::agents::region_status::is_stop_notice_of(existing, &name),
                    cx,
                );
                workspace.notify(card, cx);
            }
        })
        .detach();
    })
    .detach();
}

/// Wires the remote-work hub in `agents` to workspace windows and recent projects.
pub(crate) fn init_agent_hub_host() {
    crate::agents::hub::register_host(HubHost {
        open_project_roots,
        recent_projects: crate::project::recent::load,
        open_project_store,
        open_agent_settings,
        broadcast_agents_changed,
    });
}

fn open_project_roots(cx: &App) -> Vec<PathBuf> {
    cx.windows()
        .into_iter()
        .filter_map(|window| window.downcast::<Workspace>())
        .filter_map(|window| {
            window
                .read(cx)
                .ok()
                .and_then(|workspace| workspace.root().map(Path::to_path_buf))
        })
        .collect()
}

fn open_project_store(root: PathBuf, cx: &mut App) -> Option<Entity<AgentStore>> {
    let window =
        project_window(&root, cx).or_else(|| open_project_window_in_background(root, cx))?;
    window
        .read(cx)
        .ok()
        .map(|workspace: &Workspace| workspace.claude.clone())
}

fn open_agent_settings(cx: &mut App) {
    let target = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>());
    if let Some(window) = target {
        let _ = window.update(cx, |_, window, cx| {
            window.dispatch_action(
                Box::new(crate::base::actions::OpenSettingsSection(
                    crate::base::api::SettingsSection::Agents,
                )),
                cx,
            );
        });
    }
}

fn broadcast_agents_changed(cx: &mut App) {
    crate::plugins::plugin_services::broadcast_agents_changed(cx);
    for window in cx.windows() {
        if let Some(window) = window.downcast::<Workspace>()
            && let Ok(workspace) = window.read(cx)
        {
            workspace.plugins.read(cx).broadcast_agents_changed();
        }
    }
}

/// Wires the automation service in `flows` to workspace windows.
pub(crate) fn init_flow_workspace_host() {
    crate::flows::service::register_host(FlowWorkspaceHost {
        plugin_store_for_cwd: flow_plugin_store_for_cwd,
        plugin_stores: flow_plugin_stores,
        open_session_tab: flow_open_session_tab,
        notify: flow_notify_window,
    });
}

fn flow_plugin_store_for_cwd(cwd: &Path, cx: &App) -> Option<WeakEntity<PluginStore>> {
    let mut fallback = None;
    for window in cx.active_window().into_iter().chain(cx.windows()) {
        if let Some(window) = window.downcast::<Workspace>()
            && let Ok(workspace) = window.read(cx)
        {
            if workspace.root() == Some(cwd) {
                return Some(workspace.plugins.downgrade());
            }
            if fallback.is_none() {
                fallback = Some(workspace.plugins.downgrade());
            }
        }
    }
    fallback
}

fn flow_plugin_stores(cx: &App) -> Vec<Entity<PluginStore>> {
    cx.windows()
        .into_iter()
        .filter_map(|window| window.downcast::<Workspace>())
        .filter_map(|window| window.read(cx).ok().map(|ws| ws.plugins.clone()))
        .collect()
}

fn flow_open_session_tab(session: Entity<AgentSession>, cx: &mut App) {
    let Some(window) = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>())
    else {
        return;
    };
    let _ = window.update(cx, |workspace, window, cx| {
        workspace.open_flow_session_tab(session, window, cx);
    });
}

fn flow_notify_window(notification: Notification, shown_in_view: bool, cx: &mut App) {
    if let Some(window) = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>())
    {
        let _ = window.update(cx, |workspace, _, cx| {
            let seen = shown_in_view && workspace.flows_in_front();
            let notification = match seen {
                true => notification.quiet(),
                false => notification,
            };
            workspace.notify(notification, cx);
        });
    }
}

pub(crate) fn init_contributions(cx: &mut App) {
    super::areas::bind_keys(cx);
    crate::base::contributions::init(crate::plugins::bundled::plugins(), cx);
    crate::base::links::init(
        |window, cx| {
            Some(
                window
                    .root::<Workspace>()
                    .flatten()?
                    .read(cx)
                    .plugins
                    .entity_id(),
            )
        },
        cx,
    );
    crate::base::links::init_file_opener(
        |path, line, window, cx| {
            if !path.is_file() {
                return;
            }
            window.defer(cx, move |window, cx| {
                if let Some(workspace) = window.root::<Workspace>().flatten() {
                    workspace.update(cx, |workspace, cx| match line {
                        Some(line) => workspace.open_location(
                            flux_editor::api::Location {
                                path,
                                line,
                                start: 0,
                                end: 0,
                            },
                            true,
                            window,
                            cx,
                        ),
                        None => workspace.open_file(path, true, window, cx),
                    });
                }
            });
        },
        cx,
    );
}
