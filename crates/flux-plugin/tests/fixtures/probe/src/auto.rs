//! Commands `auto:…`: API 0.8 automations (emit, subscriptions, remote watch/status/control) and
//! API 0.9 (scoped emits, targets for the pickers, private approvals, a call's grants).

use std::cell::RefCell;
use std::collections::HashMap;

use flux_plugin_api::automation::{
    self, ApprovalAction, AutomationTarget, EventScope, EventSource, Trigger,
};
use flux_plugin_api::tools::{self, ConfirmChoice, Confirmation, ToolOutput};
use flux_plugin_api::{Event, notify, service};

thread_local! {
    static PENDING_SVC_TEXT: RefCell<HashMap<u64, String>> = RefCell::new(HashMap::new());
}

pub fn run(command: &str) {
    match command {
        "emit-spoof" => {
            // Attempt to claim `Author` on a trigger declared `source = "other-person"`: Flux must
            // clamp it to `OtherPerson`!
            let res = Trigger::new("new-message", "msg-1")
                .source(EventSource::Author)
                .self_echo(false)
                .origin_target("acc1:-100")
                .label("Team chat")
                .payload_json(r#"{"chat":"acc1:-100","text":"hi"}"#)
                .emit();
            match res {
                Ok(()) => {
                    notify::info("emitted");
                }
                Err(err) => {
                    notify::info(&format!("emit-err: {err}"));
                }
            }
        }
        "emit-unknown" => match Trigger::new("not-declared", "ev-x").emit() {
            Ok(()) => {
                notify::info("unexpected-ok");
            }
            Err(err) => {
                notify::info(&format!("emit-err: {err}"));
            }
        },
        "subs" => {
            let subs = automation::subscriptions();
            let names: Vec<String> = subs.into_iter().map(|s| s.trigger_id).collect();
            notify::info(&format!("subs: {}", names.join(",")));
        }
        "watch" => match automation::watch() {
            Ok(()) => {
                notify::info("auto-watching");
            }
            Err(err) => {
                notify::info(&format!("watch-err: {err}"));
            }
        },
        "unwatch" => match automation::unwatch() {
            Ok(()) => {
                notify::info("auto-unwatched");
            }
            Err(err) => {
                notify::info(&format!("unwatch-err: {err}"));
            }
        },
        "status" => match automation::status() {
            Ok(st) => {
                notify::info(&format!(
                    "status: kill={} flows={}",
                    st.kill_switch,
                    st.flows.len()
                ));
            }
            Err(err) => {
                notify::info(&format!("status-err: {err}"));
            }
        },
        "emit-private" => {
            let res = Trigger::new("new-message", "hidden-1")
                .origin_target("hidden:abc")
                .label("Hidden chat")
                .scope(EventScope::Private)
                .payload_json(r#"{"chat":"hidden:abc"}"#)
                .emit();
            match res {
                Ok(()) => {
                    notify::info("emitted");
                }
                Err(err) => {
                    notify::info(&format!("emit-err: {err}"));
                }
            }
        }
        "emit-bound-untargeted" => {
            match Trigger::new("new-message", "b-1")
                .scope(EventScope::Bound)
                .emit()
            {
                Ok(()) => {
                    notify::info("unexpected-ok");
                }
                Err(err) => {
                    notify::info(&format!("emit-err: {err}"));
                }
            }
        }
        "targets" => {
            automation::set_targets(&[
                AutomationTarget {
                    id: "1:-100".into(),
                    title: "Team".into(),
                    detail: Some("Group".into()),
                    open: true,
                    private: false,
                },
                AutomationTarget {
                    id: "hidden:abc".into(),
                    title: "Secret".into(),
                    detail: None,
                    open: false,
                    private: true,
                },
            ]);
            notify::info("targets-set");
        }
        "resolve-private" => {
            match automation::resolve_approval("appr-p", &ApprovalAction::Reject) {
                Ok(()) => {
                    notify::info("resolved-posted");
                }
                Err(err) => {
                    notify::info(&format!("resolve-err: {err}"));
                }
            }
        }
        "resolve" => match automation::resolve_approval("appr-1", &ApprovalAction::Approve) {
            Ok(()) => {
                notify::info("resolved-posted");
            }
            Err(err) => {
                notify::info(&format!("resolve-err: {err}"));
            }
        },
        _ => {}
    }
}

pub fn on_event(event: &Event) -> bool {
    match event {
        Event::TriggersChanged(subs) => {
            let ids: Vec<&str> = subs.iter().map(|s| s.trigger_id.as_str()).collect();
            notify::info(&format!("triggers-changed: {}", ids.join(",")));
            true
        }
        Event::FlowApproval(item) => {
            notify::info(&format!("approval: {} {}", item.id, item.title));
            true
        }
        Event::FlowApprovalResolved(id) => {
            notify::info(&format!("approval-resolved: {id}"));
            true
        }
        Event::FlowNotice(notice) => {
            notify::info(&format!("notice: {}", notice.title));
            true
        }
        Event::FlowsChanged => {
            notify::info("flows-changed");
            true
        }
        Event::ToolCalled(call) if call.tool == "grants" => {
            let grants = tools::call_grants(call.id);
            tools::respond(call.id, ToolOutput::text(&grants.join(",")));
            true
        }
        Event::ToolCalled(call) if service::is_service() && call.tool == "svc_send" => {
            let text = call
                .arguments
                .split("\"text\":\"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .unwrap_or_default()
                .to_string();
            PENDING_SVC_TEXT.with(|m| {
                m.borrow_mut().insert(call.id, text.clone());
            });
            let _ = tools::confirm(
                call.id,
                &Confirmation::new("Send", &text, "Send", "Cancel"),
            );
            true
        }
        Event::ToolConfirmed((call, choice)) if service::is_service() => {
            let text = PENDING_SVC_TEXT.with(|m| m.borrow_mut().remove(call));
            if let Some(text) = text {
                if *choice == ConfirmChoice::Confirmed {
                    tools::respond(*call, ToolOutput::text(&format!("sent: {text}")));
                } else {
                    tools::respond(*call, ToolOutput::error("rejected"));
                }
                true
            } else {
                false
            }
        }
        _ => false,
    }
}
