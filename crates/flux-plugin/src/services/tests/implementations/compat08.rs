//! Plugins built for the API 0.8 run on this Flux (chat automations): the frozen probe
//! `tests/fixtures/probe-0.8.wasm` — built with the 0.8 SDK, never rebuilt — with a manifest that
//! says `api = "0.8"`.

use serde_json::Map;

use crate::api::events::Event;
use crate::automation::{AutomationCall, EventScope, TriggerSource};
use crate::runtime::{HostCall, MessageKind};
use crate::services::tests::{palette, plugin_folder, start};

/// The frozen probe of the API 0.8.
const PROBE_08: &[u8] = include_bytes!("../../../../tests/fixtures/probe-0.8.wasm");

#[test]
fn a_0_8_plugin_works_through_compat() {
    let entry = plugin_folder(
        "test.v08",
        "0.8",
        PROBE_08,
        "project = \"none\"\nautomations = true",
        &["auto:emit-spoof", "auto:watch", "auto:unwatch"],
        "[[triggers]]\nid = \"new-message\"\ntitle = \"New Message\"\nsource = \"other-person\"\n",
    );
    let mut probe = start(entry, None, Map::new());

    // `automation.emit` of 0.8 is an open event.
    probe.instance.run_command("auto:emit-spoof", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Emit(ev),
            ..
        }) => {
            assert_eq!(ev.event_id, "test.v08:msg-1");
            assert_eq!(ev.source, TriggerSource::OtherPerson);
            assert_eq!(ev.scope, EventScope::Open);
        }
        other => panic!("expected Automation::Emit, got {other:?}"),
    }
    assert_eq!(probe.notification(), "emitted");

    // The 0.8 events reach it unchanged.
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
        .send_event(Event::FlowApprovalResolved("appr-8".into()));
    assert_eq!(probe.notification(), "approval-resolved: appr-8");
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
