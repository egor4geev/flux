//! Plugins built for the API 0.9 run on this Flux (offline media & vision): the frozen probe
//! `tests/fixtures/probe-0.9.wasm` — built with the 0.9 SDK, never rebuilt — with a manifest that
//! says `api = "0.9"`.

use serde_json::Map;

use crate::api::events::Event;
use crate::automation::{AutomationCall, EventScope, TriggerSource};
use crate::runtime::{HostCall, MessageKind};
use crate::services::tests::{palette, plugin_folder, start};

/// The frozen probe of the API 0.9.
const PROBE_09: &[u8] = include_bytes!("../../../../tests/fixtures/probe-0.9.wasm");

#[test]
fn a_0_9_plugin_works_through_compat() {
    let entry = plugin_folder(
        "test.v09",
        "0.9",
        PROBE_09,
        "project = \"none\"\nautomations = true",
        &["auto:emit-spoof", "auto:watch", "auto:unwatch"],
        "[[triggers]]\nid = \"new-message\"\ntitle = \"New Message\"\nsource = \"other-person\"\n",
    );
    let mut probe = start(entry, None, Map::new());

    probe.instance.run_command("auto:emit-spoof", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Emit(ev),
            ..
        }) => {
            assert_eq!(ev.event_id, "test.v09:msg-1");
            assert_eq!(ev.source, TriggerSource::OtherPerson);
            assert_eq!(ev.scope, EventScope::Open);
            assert!(ev.attachments.is_empty());
        }
        other => panic!("expected Automation::Emit, got {other:?}"),
    }
    assert_eq!(probe.notification(), "emitted");

    probe.instance.run_command("auto:watch", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Watch(true),
            ..
        }) => {}
        other => panic!("expected Automation::Watch(true), got {other:?}"),
    }
    assert_eq!(probe.notification(), "auto-watching");
    probe
        .instance
        .send_event(Event::FlowApprovalResolved("appr-9".into()));
    assert_eq!(probe.notification(), "approval-resolved: appr-9");
    probe.instance.send_event(Event::FlowsChanged);
    assert_eq!(probe.notification(), "flows-changed");

    probe.instance.run_command("auto:unwatch", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Watch(false),
            ..
        }) => {}
        other => panic!("expected Automation::Watch(false), got {other:?}"),
    }
    assert_eq!(probe.notification(), "auto-unwatched");
}
