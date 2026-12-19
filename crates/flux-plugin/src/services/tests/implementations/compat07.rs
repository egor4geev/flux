//! Plugins built for the API 0.7 run on this Flux (automations, part 2): the frozen probe
//! `tests/fixtures/probe-0.7.wasm` — built with the 0.7 SDK, never rebuilt — with a manifest that
//! says `api = "0.7"`.

use serde_json::Map;

use crate::api::events::Event;
use crate::claude_remote::{
    RemoteCall, RemoteEvent, RemoteMode, RemoteReply, RemoteSession, SessionState, send_to,
};
use crate::runtime::{HostCall, MessageKind};
use crate::services::tests::{palette, plugin_folder, remote_broadcast_lock, start};

/// The frozen probe of the API 0.7.
const PROBE_07: &[u8] = include_bytes!("../../../../tests/fixtures/probe-0.7.wasm");

#[test]
fn a_0_7_plugin_works_through_compat_and_ignores_0_8_events() {
    let _guard = remote_broadcast_lock();
    let entry = plugin_folder(
        "test.v07",
        "0.7",
        PROBE_07,
        "project = \"none\"\nagent = true\nagent-remote = true",
        &["remote:watch", "remote:sessions", "remote:unwatch"],
        "",
    );
    let mut probe = start(entry, None, Map::new());

    // 0.8 automation events never reach or stop a 0.7 plugin.
    probe.instance.send_event(Event::FlowsChanged);
    probe
        .instance
        .send_event(Event::TriggersChanged(Vec::new()));
    probe
        .instance
        .send_event(Event::FlowApprovalResolved("appr-1".into()));

    probe.instance.run_command("remote:watch", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Claude {
            call: RemoteCall::Watch(true),
            reply,
        }) => reply.send(RemoteReply::Done).unwrap(),
        other => panic!("expected Watch(true), got {other:?}"),
    }
    assert_eq!(probe.notification(), "watching");

    // Direct events (0.7's AgentSessionGone & targeted Action) work without racing on global broadcast.
    probe
        .instance
        .send_event(Event::AgentSessionGone("s-07".into()));
    assert_eq!(probe.notification(), "gone s-07");

    send_to(
        "test.v07",
        RemoteEvent::Action {
            session: "s-07".into(),
            action: "continue".into(),
        },
    );
    assert_eq!(probe.notification(), "action s-07 continue");

    probe.instance.run_command("remote:sessions", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Claude {
            call: RemoteCall::Sessions,
            reply,
        }) => reply
            .send(RemoteReply::Sessions(vec![RemoteSession {
                id: "s-07".into(),
                agent: "gemini".into(),
                agent_name: "Gemini".into(),
                project: "/p".into(),
                title: "Hi".into(),
                state: SessionState::Idle,
                activity: String::new(),
                mode: RemoteMode::Ask,
                window: Some(1),
                updated: 0,
                request: None,
                unseen: false,
                context: None,
                model: None,
            }]))
            .unwrap(),
        other => panic!("expected Sessions, got {other:?}"),
    }
    assert_eq!(probe.notification(), "sessions: gemini:s-07");

    probe.instance.run_command("remote:unwatch", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Claude {
            call: RemoteCall::Watch(false),
            reply,
        }) => reply.send(RemoteReply::Done).unwrap(),
        other => panic!("expected Watch(false), got {other:?}"),
    }
    assert_eq!(probe.notification(), "unwatched");
}
