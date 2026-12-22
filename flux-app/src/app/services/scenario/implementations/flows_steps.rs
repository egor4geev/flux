use std::time::Duration;

use gpui::{AnyWindowHandle, AsyncApp};

use crate::app::services::scenario::STEP_PAUSE;

/// A `hub:` step: the call as a plugin makes it; the reply printed as `HUB <call> <reply>` — at
/// once, or when it comes (within half a minute).
pub(crate) fn flows_step(cmd: &str, window: AnyWindowHandle, cx: &mut AsyncApp) -> Duration {
    match cmd {
        "create-telegram" | "create-tracker" => {
            let kind = if cmd == "create-telegram" {
                crate::flows::templates::TemplateKind::TelegramResponder
            } else {
                crate::flows::templates::TemplateKind::TrackerSummon
            };
            let created = window
                .downcast::<crate::workspace::Workspace>()
                .and_then(|win| {
                    win.update(cx, |workspace, _, cx| {
                        let view = workspace.flows_view_entity(cx);
                        view.update(cx, |view, cx| view.scenario_create_template(kind, true, cx))
                    })
                    .ok()
                })
                .flatten();
            println!("FLOWS {cmd} -> {created:?}");
            return STEP_PAUSE * 2;
        }
        "create-private-telegram" => {
            let created = window
                .downcast::<crate::workspace::Workspace>()
                .and_then(|win| {
                    win.update(cx, |workspace, _, cx| {
                        let view = workspace.flows_view_entity(cx);
                        view.update(cx, |view, cx| {
                            view.scenario_create_private_telegram(true, cx)
                        })
                    })
                    .ok()
                })
                .flatten();
            println!("FLOWS create-private-telegram -> {created:?}");
            return STEP_PAUSE * 2;
        }
        "trigger-private-telegram" => {
            let _ = cx.update(|cx| {
                if let Some(model) = crate::flows::service::global(cx) {
                    let event = flux_flow::TriggerEvent {
                        scope: flux_flow::EventScope::Private,
                        event_id: format!("scen-priv:{}", crate::flows::view::now_unix_secs()),
                        plugin_id: "flux.fluxgram".into(),
                        trigger_id: "mention".into(),
                        created_at_unix: crate::flows::view::now_unix_secs(),
                        source: flux_flow::EventSource::OtherPerson,
                        is_self_echo: false,
                        origin_target: Some("hidden:demo".into()),
                        label: "Hidden chat".into(),
                        payload: serde_json::json!({
                            "chat": "hidden:demo",
                            "chat_title": "Hidden chat",
                            "chat_kind": "private chat",
                            "message_id": "202",
                            "sender": "Hidden",
                            "text": "Private test message",
                            "is_mention": true,
                            "is_direct": true,
                        }),
                        attachments: Vec::new(),
                    };
                    model.read(cx).post_test_event(event);
                }
            });
            println!("FLOWS trigger-private-telegram -> posted");
            return STEP_PAUSE * 4;
        }
        "trigger-telegram" => {
            let _ = cx.update(|cx| {
                if let Some(model) = crate::flows::service::global(cx) {
                    let event = flux_flow::TriggerEvent {
                        scope: Default::default(),
                        event_id: format!("scen:{}", crate::flows::view::now_unix_secs()),
                        plugin_id: "flux.fluxgram".into(),
                        trigger_id: "mention".into(),
                        created_at_unix: crate::flows::view::now_unix_secs(),
                        source: flux_flow::EventSource::OtherPerson,
                        is_self_echo: false,
                        origin_target: Some("demo:1001".into()),
                        label: "Team Chat".into(),
                        payload: serde_json::json!({
                            "chat": "demo:1001",
                            "chat_title": "Team Chat",
                            "chat_kind": "group",
                            "message_id": "101",
                            "sender": "Alex",
                            "text": "Hey, can you confirm the deploy status?",
                            "is_mention": true,
                            "is_direct": false,
                        }),
                        attachments: Vec::new(),
                    };
                    model.read(cx).post_test_event(event);
                }
            });
            println!("FLOWS trigger-telegram -> posted");
            return STEP_PAUSE * 4;
        }
        "approve-first" => {
            let approved = cx
                .update(|cx| {
                    let model = crate::flows::service::global(cx)?;
                    let id = model
                        .read(cx)
                        .snapshot()
                        .pending_approvals
                        .first()?
                        .approval_id
                        .clone();
                    model.update(cx, |m, cx| {
                        m.resolve_approval(id.clone(), flux_flow::ApprovalResolution::Approve, cx);
                    });
                    Some(id)
                })
                .ok()
                .flatten();
            println!("FLOWS approve-first -> {approved:?}");
            return STEP_PAUSE * 3;
        }
        "stop-all" | "resume-all" => {
            let active = cmd == "stop-all";
            let _ = cx.update(|cx| {
                if let Some(model) = crate::flows::service::global(cx) {
                    model.update(cx, |m, cx| m.set_kill_switch(active, cx));
                }
            });
            println!("FLOWS {cmd} -> ok");
            return STEP_PAUSE * 2;
        }
        "status" => {
            let line = cx
                .update(|cx| {
                    let Some(model) = crate::flows::service::global(cx) else {
                        return "uninitialized".to_string();
                    };
                    let m = model.read(cx);
                    let s = m.snapshot();
                    format!(
                        "ready={} flows={} approvals={} private={} runs={} queue={} digest={} kill={}",
                        m.is_ready(),
                        s.flows.len(),
                        s.pending_approvals.len(),
                        s.private_approvals.len(),
                        m.recent_runs().len(),
                        s.paused_queue.len(),
                        s.digest.len(),
                        s.kill_switch,
                    )
                })
                .unwrap_or_else(|_| "error".into());
            println!("FLOWS status {line}");
            return STEP_PAUSE;
        }
        "dry-run" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_dry_run(cx));
                })
            });
            println!("FLOWS dry-run -> triggered");
            return STEP_PAUSE * 4;
        }
        "highlight-run" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_highlight_latest_run(cx));
                })
            });
            println!("FLOWS highlight-run -> ok");
            return STEP_PAUSE * 2;
        }
        "fit" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_fit(cx));
                })
            });
            println!("FLOWS fit -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("select-node:") => {
            let rest = &other["select-node:".len()..];
            let (node_id, tab) = rest.split_once(':').unwrap_or((rest, "settings"));
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_select_node(node_id, tab, cx));
                })
            });
            println!("FLOWS select-node {node_id}:{tab} -> ok");
            return STEP_PAUSE * 2;
        }
        other if other.starts_with("select-nodes:") => {
            let ids: Vec<&str> = other["select-nodes:".len()..].split(',').collect();
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_select_nodes(&ids, cx));
                })
            });
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE * 2;
        }
        other if other.starts_with("select-zone:") => {
            let zone_id = &other["select-zone:".len()..];
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_select_zone(zone_id, cx));
                })
            });
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("left:") => {
            let arg = &other["left:".len()..];
            let (open, tab) = match arg {
                "close" => (false, None),
                "open" => (true, None),
                "blocks" => (true, Some("blocks")),
                "flows" => (true, Some("flows")),
                _ => (true, None),
            };
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_set_left(open, tab, cx));
                })
            });
            println!("FLOWS left:{arg} -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("pulse:") => {
            let open = &other["pulse:".len()..] == "open";
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_set_pulse(open, cx));
                })
            });
            println!("FLOWS pulse:{open} -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("zoom:") => {
            let factor = other["zoom:".len()..].parse::<f32>().unwrap_or(1.0);
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_zoom(factor, cx));
                })
            });
            println!("FLOWS zoom:{factor} -> ok");
            return STEP_PAUSE;
        }
        "new-blank" => {
            let created = window
                .downcast::<crate::workspace::Workspace>()
                .and_then(|win| {
                    win.update(cx, |workspace, _, cx| {
                        let view = workspace.flows_view_entity(cx);
                        view.update(cx, |view, cx| view.scenario_create_blank(cx))
                    })
                    .ok()
                })
                .flatten();
            println!("FLOWS new-blank -> {created:?}");
            return STEP_PAUSE * 2;
        }
        "open-picker" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, window, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_open_picker(None, window, cx));
                })
            });
            println!("FLOWS open-picker -> ok");
            return STEP_PAUSE * 2;
        }
        other if other.starts_with("open-picker:") => {
            let edge_id = other["open-picker:".len()..].to_string();
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, window, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| {
                        view.scenario_open_picker(Some(edge_id.clone()), window, cx)
                    });
                })
            });
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE * 2;
        }
        "close-picker" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, window, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_close_picker(window, cx));
                })
            });
            println!("FLOWS close-picker -> ok");
            return STEP_PAUSE;
        }
        "open-ai-builder" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, window, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_open_ai_builder(window, cx));
                })
            });
            println!("FLOWS open-ai-builder -> ok");
            return STEP_PAUSE * 2;
        }
        "close-ai-builder" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, window, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_close_ai_builder(window, cx));
                })
            });
            println!("FLOWS close-ai-builder -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("run-ai-builder:") => {
            let prompt = other["run-ai-builder:".len()..].replace('_', " ");
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, window, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| {
                        view.scenario_run_ai_builder(&prompt, window, cx)
                    });
                })
            });
            println!("FLOWS run-ai-builder -> ok");
            return STEP_PAUSE * 2;
        }
        "open-flow-settings" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_open_flow_settings(cx));
                })
            });
            println!("FLOWS open-flow-settings -> ok");
            return STEP_PAUSE * 2;
        }
        other if other.starts_with("create-group:") => {
            let name = other["create-group:".len()..].replace('_', " ");
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_create_project_group(&name, cx));
                })
            });
            println!("FLOWS create-group -> ok");
            return STEP_PAUSE * 2;
        }
        other if other.starts_with("add-block:") => {
            let catalog_id = &other["add-block:".len()..];
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_add_block(catalog_id, cx));
                })
            });
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE * 2;
        }
        other if other.starts_with("hover-edge:") => {
            let arg = &other["hover-edge:".len()..];
            let edge_opt = (arg != "none").then(|| arg.to_string());
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_hover_edge(edge_opt, cx));
                })
            });
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("connect:") => {
            let parts: Vec<&str> = other["connect:".len()..].split(':').collect();
            if parts.len() == 3 {
                let (from, port, to) = (parts[0], parts[1], parts[2]);
                let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                    win.update(cx, |workspace, _, cx| {
                        let view = workspace.flows_view_entity(cx);
                        view.update(cx, |view, cx| view.scenario_connect(from, port, to, cx));
                    })
                });
            }
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE * 2;
        }
        other if other.starts_with("disconnect:") => {
            let edge_id = &other["disconnect:".len()..];
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_disconnect(edge_id, cx));
                })
            });
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("move-node:") => {
            let parts: Vec<&str> = other["move-node:".len()..].split(':').collect();
            if parts.len() == 3
                && let (Ok(x), Ok(y)) = (parts[1].parse::<f32>(), parts[2].parse::<f32>())
            {
                let node_id = parts[0];
                let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                    win.update(cx, |workspace, _, cx| {
                        let view = workspace.flows_view_entity(cx);
                        view.update(cx, |view, cx| view.scenario_move_node(node_id, x, y, cx));
                    })
                });
            }
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE;
        }
        other if other.starts_with("delete-node:") => {
            let node_id = &other["delete-node:".len()..];
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_delete_node(node_id, cx));
                })
            });
            println!("FLOWS {other} -> ok");
            return STEP_PAUSE;
        }
        "auto-layout" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_auto_layout(cx));
                })
            });
            println!("FLOWS auto-layout -> ok");
            return STEP_PAUSE * 2;
        }
        "undo" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_undo(cx));
                })
            });
            println!("FLOWS undo -> ok");
            return STEP_PAUSE * 2;
        }
        "redo" => {
            let _ = window.downcast::<crate::workspace::Workspace>().map(|win| {
                win.update(cx, |workspace, _, cx| {
                    let view = workspace.flows_view_entity(cx);
                    view.update(cx, |view, cx| view.scenario_redo(cx));
                })
            });
            println!("FLOWS redo -> ok");
            return STEP_PAUSE * 2;
        }
        other => println!("FLOWS unknown:{other}"),
    }
    STEP_PAUSE
}
