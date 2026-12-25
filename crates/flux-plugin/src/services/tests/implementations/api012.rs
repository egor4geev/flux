//! API 0.12 against the probe: a view's looks, the chats open in the window and a text for one. The
//! probe's commands are in `tests/fixtures/probe/src/api12.rs`.

use serde_json::Map;

use crate::api::agent::OpenChat;
use crate::api::ui::Look;
use crate::runtime::{HostCall, MessageKind, WindowCall, WindowReply};
use crate::services::tests::{Probe, palette, probe_manifest, start, with_argument};

const NOTES: &str = "[[tool-windows]]\nid = \"notes\"\ntitle = \"Notes\"\nlocation = \"window\"\n\
                     width = 818\nheight = 540\n";

fn started(id: &str, permissions: &str) -> Option<Probe> {
    let commands = ["v12:view", "v12:plain", "v12:chats", "v12:draft"];
    let entry = probe_manifest(id, permissions, &commands, NOTES)?;
    Some(start(entry, None, Map::new()))
}

#[test]
fn a_view_brings_the_looks_of_its_elements() {
    let Some(mut probe) = started("test.looks", "project = \"none\"") else {
        return;
    };
    probe.instance.run_command("v12:view", palette());
    let MessageKind::Call(HostCall::SetView { view, styles, .. }) = probe.next() else {
        panic!("expected a view");
    };
    let looks: Vec<(&str, Option<Look>)> = styles
        .iter()
        .map(|style| {
            (
                view.elements[style.element as usize].id.as_str(),
                style.look,
            )
        })
        .collect();
    assert_eq!(
        looks,
        [
            ("list", Some(Look::Pane)),
            ("search", Some(Look::Search)),
            ("text", Some(Look::Paper)),
            ("new", Some(Look::Quiet)),
        ]
    );
    assert_eq!(styles[0].width, Some(210));
    assert_eq!(styles[3].keys.as_deref(), Some("cmd-n"));

    probe.instance.run_command("v12:plain", palette());
    let MessageKind::Call(HostCall::SetView { styles, .. }) = probe.next() else {
        panic!("expected a view");
    };
    assert!(styles.is_empty());
}

#[test]
fn a_text_goes_to_the_field_of_an_open_chat() {
    let Some(mut probe) = started("test.draft", "agent = true") else {
        return;
    };
    probe.instance.run_command("v12:chats", palette());
    let MessageKind::Call(HostCall::Window { call, reply }) = probe.next() else {
        panic!("expected a window call");
    };
    assert_eq!(call, WindowCall::OpenChats);
    reply
        .send(WindowReply::Chats(vec![OpenChat {
            id: "chat-7".into(),
            title: "Fix the sign-in".into(),
            agent: "claude".into(),
            active: true,
        }]))
        .unwrap();
    assert_eq!(probe.notification(), "chats: chat-7 Fix the sign-in true");

    probe
        .instance
        .run_command("v12:draft", with_argument("chat-7"));
    let MessageKind::Call(HostCall::Window { call, reply }) = probe.next() else {
        panic!("expected a window call");
    };
    assert_eq!(
        call,
        WindowCall::AddToDraft {
            chat: "chat-7".into(),
            text: "From a note".into(),
        }
    );
    reply
        .send(WindowReply::Done(Err("The chat is closed".into())))
        .unwrap();
    assert_eq!(probe.notification(), "not added: The chat is closed");
}

/// Without the `agent` permission the window isn't asked at all.
#[test]
fn chats_need_the_agent_permission() {
    let Some(mut probe) = started("test.draft-refused", "project = \"none\"") else {
        return;
    };
    assert_eq!(probe.run("v12:chats"), "chats: ");
    probe
        .instance
        .run_command("v12:draft", with_argument("chat-7"));
    let refused = probe.notification();
    assert!(refused.starts_with("not added: "), "{refused}");
}
