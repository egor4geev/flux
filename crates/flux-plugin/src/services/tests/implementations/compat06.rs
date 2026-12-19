//! Plugins built for the API 0.6 run on this Flux (agents, part 4): the frozen probe
//! `tests/fixtures/probe-0.6.wasm` — built with the 0.6 SDK (Flux 0.6.3), never rebuilt — with a
//! manifest that says `api = "0.6"`.

use serde_json::Map;

use crate::api::events::Event;
use crate::claude_remote::{
    RemoteCall, RemoteEvent, RemoteMode, RemoteReply, RemoteSession, SessionState, broadcast,
    send_to,
};
use crate::runtime::{HostCall, MessageKind, WindowCall, WindowReply};
use crate::services::tests::{palette, plugin_folder, remote_broadcast_lock, start};

/// The frozen probe of the API 0.6.
const PROBE_06: &[u8] = include_bytes!("../../../../tests/fixtures/probe-0.6.wasm");

#[test]
fn a_0_6_plugin_works_through_compat_and_ignores_0_7_events() {
    let _guard = remote_broadcast_lock();
    let entry = plugin_folder(
        "test.v06",
        "0.6",
        PROBE_06,
        "project = \"none\"\nclaude = true\nclaude-remote = true",
        &[
            "remote:claude",
            "remote:watch",
            "remote:sessions",
            "remote:unwatch",
        ],
        "",
    );
    let mut probe = start(entry, None, Map::new());

    // 0.7's `AgentsChanged` doesn't reach or stop a 0.6 plugin.
    probe.instance.send_event(Event::AgentsChanged);

    // 0.6 `claude.new-session` delegates to 0.7 `agent.new-session` with `agent: None` (default).
    probe.instance.run_command("remote:claude", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Window {
            call: WindowCall::NewClaudeSession(spec),
            reply,
        }) => {
            assert_eq!(spec.agent, None);
            assert_eq!(spec.prompt.as_deref(), Some("Hi"));
            reply.send(WindowReply::Session(Ok("s-06".into()))).unwrap();
        }
        other => panic!("expected NewClaudeSession, got {other:?}"),
    }
    assert_eq!(probe.notification(), "claude session: s-06");

    // 0.6 `claude-remote` delegates to 0.7 `agent-remote`, mapping sessions & events cleanly.
    probe.instance.run_command("remote:watch", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Claude {
            call: RemoteCall::Watch(true),
            reply,
        }) => reply.send(RemoteReply::Done).unwrap(),
        other => panic!("expected Watch(true), got {other:?}"),
    }
    assert_eq!(probe.notification(), "watching");

    broadcast(RemoteEvent::SessionGone("s-gone".into()));
    assert_eq!(probe.notification(), "gone s-gone");

    send_to(
        "test.v06",
        RemoteEvent::Action {
            session: "s-06".into(),
            action: "continue".into(),
        },
    );
    assert_eq!(probe.notification(), "action s-06 continue");

    probe.instance.run_command("remote:sessions", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Claude {
            call: RemoteCall::Sessions,
            reply,
        }) => reply
            .send(RemoteReply::Sessions(vec![RemoteSession {
                id: "s-06".into(),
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
    assert_eq!(probe.notification(), "sessions: s-06");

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
