//! API 0.8 automations tests: manifest triggers, source clamping, service-only emit enforcement,
//! subscriptions, remote watch/post-only control, and service-role tools; API 0.9: scoped emits,
//! targets for the pickers, a call's grants and private approvals.

use std::collections::HashMap;
use std::sync::Arc;

use futures::channel::mpsc::unbounded;
use serde_json::Map;

use crate::api::events::Event;
use crate::api::tools::{ConfirmChoice, ToolCall};
use crate::automation::{
    self, ApprovalAction, ApprovalItem, AutomationCall, AutomationEvent, AutomationReply,
    EngineStatus, EventScope, TriggerSource, TriggerSub,
};
use crate::log::PluginLog;
use crate::runtime::{HostCall, Instance, InstanceConfig, InstanceRole, MessageKind};
use crate::services::tests::{palette, plugin_folder, probe_wasm, start, temp_dir};

#[test]
fn automation_emit_clamps_source_enforces_service_and_delivers_subscriptions() {
    let Some(wasm) = probe_wasm() else {
        return;
    };
    let entry = plugin_folder(
        "test.auto",
        crate::API_VERSION,
        wasm,
        "project = \"none\"\nautomations = true",
        &[
            "auto:emit-spoof",
            "auto:emit-unknown",
            "auto:subs",
            "auto:watch",
            "auto:status",
            "auto:resolve",
            "auto:unwatch",
        ],
        r#"
[[triggers]]
id = "new-message"
title = "New Message"
source = "other-person"
"#,
    );
    let mut probe = start(entry, None, Map::new());

    // Push subscriptions -> plugin receives TriggersChanged and sees them via subscriptions().
    let mut subs = HashMap::new();
    subs.insert(
        "test.auto".to_string(),
        vec![TriggerSub {
            trigger_id: "new-message".into(),
            settings: "{}".into(),
        }],
    );
    automation::set_subscriptions(subs);
    assert_eq!(probe.notification(), "triggers-changed: new-message");

    probe.instance.run_command("auto:subs", palette());
    assert_eq!(probe.notification(), "subs: new-message");

    // Emit attempting to spoof Author on an other-person trigger -> clamped to OtherPerson,
    // event_id namespaced by plugin id!
    probe.instance.run_command("auto:emit-spoof", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Emit(ev),
            reply,
        }) => {
            assert!(reply.is_none());
            assert_eq!(ev.plugin_id, "test.auto");
            assert_eq!(ev.trigger_id, "new-message");
            assert_eq!(ev.event_id, "test.auto:msg-1");
            assert_eq!(ev.source, TriggerSource::OtherPerson);
            assert_eq!(ev.origin_target.as_deref(), Some("acc1:-100"));
        }
        other => panic!("expected Automation::Emit, got {other:?}"),
    }
    assert_eq!(probe.notification(), "emitted");

    // Undeclared trigger is rejected cleanly.
    probe.instance.run_command("auto:emit-unknown", palette());
    assert!(probe.notification().starts_with("emit-err:"));

    // Remote watch, status, post-only resolve, and broadcast events.
    probe.instance.run_command("auto:watch", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Watch(true),
            reply,
        }) => assert!(reply.is_none()),
        other => panic!("expected Automation::Watch(true), got {other:?}"),
    }
    assert_eq!(probe.notification(), "auto-watching");

    automation::broadcast(AutomationEvent::Approval(ApprovalItem {
        id: "appr-1".into(),
        flow_id: "f1".into(),
        flow_name: "Responder".into(),
        run_id: "r1".into(),
        title: "Reply".into(),
        target: Some("acc1:-100".into()),
        draft_text: "Hello!".into(),
        allow_edit: true,
        tainted: true,
        created_at_unix: 100,
        expires_at_unix: None,
    }));
    assert_eq!(probe.notification(), "approval: appr-1 Reply");

    probe.instance.run_command("auto:status", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Status,
            reply,
        }) => reply
            .expect("status needs reply")
            .send(AutomationReply::Status(EngineStatus {
                kill_switch: false,
                flows: Vec::new(),
                pending_approvals: Vec::new(),
                digest: Vec::new(),
            }))
            .unwrap(),
        other => panic!("expected Automation::Status, got {other:?}"),
    }
    assert_eq!(probe.notification(), "status: kill=false flows=0");

    // Post-only resolve returns immediately without waiting for reply.
    probe.instance.run_command("auto:resolve", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call:
                AutomationCall::ResolveApproval {
                    approval_id,
                    action,
                },
            reply,
        }) => {
            assert!(reply.is_none());
            assert_eq!(approval_id, "appr-1");
            assert_eq!(action, ApprovalAction::Approve);
        }
        other => panic!("expected Automation::ResolveApproval, got {other:?}"),
    }
    assert_eq!(probe.notification(), "resolved-posted");

    automation::broadcast(AutomationEvent::ApprovalResolved("appr-1".into()));
    assert_eq!(probe.notification(), "approval-resolved: appr-1");

    probe.instance.run_command("auto:unwatch", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Watch(false),
            reply,
        }) => assert!(reply.is_none()),
        other => panic!("expected Automation::Watch(false), got {other:?}"),
    }
    assert_eq!(probe.notification(), "auto-unwatched");
}

#[test]
fn service_plugin_rejects_window_emit_and_handles_service_tools() {
    let Some(wasm) = probe_wasm() else {
        return;
    };
    let dir = temp_dir("test.svcauto");
    let manifest = format!(
        r#"id = "test.svcauto"
name = "SvcAuto"
version = "0.1.0"
api = "{}"
wasm = "probe.wasm"
service = true

[permissions]
project = "none"

[[commands]]
id = "auto:emit-spoof"
title = "emit"

[[triggers]]
id = "new-message"
title = "New Message"

[[tools]]
name = "svc_send"
title = "Send"
description = "Sends a test message."
write = true
target-arg = "chat"
"#,
        crate::API_VERSION
    );
    std::fs::write(dir.join("flux-plugin.toml"), manifest).unwrap();
    std::fs::write(dir.join("probe.wasm"), wasm).unwrap();
    let entry = Arc::new(
        crate::registry::load_dir(&dir, crate::registry::PluginSource::Installed).unwrap(),
    );

    // Window instance of a service plugin must NOT emit triggers.
    let mut win_probe = start((*entry).clone(), None, Map::new());
    win_probe.instance.run_command("auto:emit-spoof", palette());
    assert!(win_probe.notification().contains("only from their service"));

    // Service instance CAN answer ToolCalled with ToolConfirm and ToolRespond!
    let (tx, mut rx) = unbounded();
    let log = PluginLog::memory();
    let svc = Instance::start(InstanceConfig {
        entry,
        role: InstanceRole::Service,
        project_root: None,
        language: "en".into(),
        settings: Map::new(),
        messages: tx,
        log,
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut next_msg = || {
        while std::time::Instant::now() < deadline {
            if let Ok(msg) = rx.try_recv() {
                if matches!(msg.kind, MessageKind::Logged) {
                    continue;
                }
                return msg.kind;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("timed out waiting for service message");
    };
    assert!(matches!(next_msg(), MessageKind::Started));

    svc.send_event(Event::ToolCalled(ToolCall {
        id: 77,
        tool: "svc_send".into(),
        arguments: r#"{"text":"from flow"}"#.into(),
    }));
    match next_msg() {
        MessageKind::Call(HostCall::ToolConfirm { call, card }) => {
            assert_eq!(call, 77);
            assert_eq!(card.text, "from flow");
        }
        other => panic!("expected ToolConfirm from service, got {other:?}"),
    }
    svc.send_event(Event::ToolConfirmed((77, ConfirmChoice::Confirmed)));
    match next_msg() {
        MessageKind::Call(HostCall::ToolRespond { call, output, .. }) => {
            assert_eq!(call, 77);
            assert!(!output.error);
            assert_eq!(output.text, "sent: from flow");
        }
        other => panic!("expected ToolRespond from service, got {other:?}"),
    }
}

#[test]
fn api_09_scoped_emits_targets_grants_and_private_approvals() {
    let Some(wasm) = probe_wasm() else {
        return;
    };
    let entry = plugin_folder(
        "test.auto09",
        crate::API_VERSION,
        wasm,
        "project = \"none\"",
        &[
            "auto:emit-private",
            "auto:emit-bound-untargeted",
            "auto:targets",
            "auto:resolve-private",
        ],
        r#"
[[triggers]]
id = "new-message"
title = "New Message"
target-field = "chat"
target-title = "Chat"

[[tools]]
name = "grants"
title = "Grants"
description = "Answers with the call's grants."
target-arg = "chat"
"#,
    );
    let mut probe = start(entry, None, Map::new());

    // A private event carries its scope and target.
    probe.instance.run_command("auto:emit-private", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Emit(ev),
            ..
        }) => {
            assert_eq!(ev.scope, EventScope::Private);
            assert_eq!(ev.origin_target.as_deref(), Some("hidden:abc"));
            assert_eq!(ev.label, "Hidden chat");
        }
        other => panic!("expected Automation::Emit, got {other:?}"),
    }
    assert_eq!(probe.notification(), "emitted");

    // A bound event must name its target.
    probe
        .instance
        .run_command("auto:emit-bound-untargeted", palette());
    assert!(probe.notification().contains("needs its origin-target"));

    // Targets land in the registry and the subscribers hear of it.
    let mut changes = automation::subscribe_targets();
    probe.instance.run_command("auto:targets", palette());
    assert_eq!(probe.notification(), "targets-set");
    let targets = automation::targets_for("test.auto09");
    assert_eq!(targets.len(), 2);
    assert!(targets[0].open && !targets[0].private);
    assert!(targets[1].private);
    let mut heard = false;
    while let Ok(plugin) = changes.try_recv() {
        heard |= plugin == "test.auto09";
    }
    assert!(heard);

    // A call's grants, only for this plugin's call.
    automation::set_call_grants("test.auto09", 9001, vec!["hidden:abc".into(), "1:7".into()]);
    probe.instance.send_event(Event::ToolCalled(ToolCall {
        id: 9001,
        tool: "grants".into(),
        arguments: "{}".into(),
    }));
    match probe.next() {
        MessageKind::Call(HostCall::ToolRespond { call, output, .. }) => {
            assert_eq!(call, 9001);
            assert_eq!(output.text, "hidden:abc,1:7");
        }
        other => panic!("expected ToolRespond, got {other:?}"),
    }
    automation::clear_call_grants(9001);

    // Without the automations permission, only a private approval delivered to the plugin
    // resolves.
    probe
        .instance
        .run_command("auto:resolve-private", palette());
    assert!(probe.notification().contains("automations = true"));
    automation::allow_private_approval("test.auto09", "appr-p");
    probe
        .instance
        .run_command("auto:resolve-private", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call:
                AutomationCall::ResolveApproval {
                    approval_id,
                    action,
                },
            ..
        }) => {
            assert_eq!(approval_id, "appr-p");
            assert_eq!(action, ApprovalAction::Reject);
        }
        other => panic!("expected Automation::ResolveApproval, got {other:?}"),
    }
    assert_eq!(probe.notification(), "resolved-posted");
    automation::forget_private_approval("appr-p");

    // The targets go with the instance (its thread ends after the drop).
    drop(probe);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !automation::targets_for("test.auto09").is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "targets outlived the instance"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
