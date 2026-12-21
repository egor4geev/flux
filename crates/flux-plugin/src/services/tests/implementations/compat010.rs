//! A real 0.10 component keeps its media imports and its pre-0.11 event layout.

use serde_json::Map;

use crate::api::agent_remote::AgentImage;
use crate::api::events::Event;
use crate::api::tools::ToolCall;
use crate::runtime::{HostCall, MessageKind};
use crate::services::tests::{plugin_folder, start};

#[test]
fn a_0_10_plugin_keeps_media_and_skips_agent_images() {
    let entry = plugin_folder(
        "test.v010",
        "0.10",
        include_bytes!("../../../../tests/fixtures/probe-0.10.wasm"),
        "project = \"none\"",
        &[],
        "",
    );
    let mut probe = start(entry, None, Map::new());
    let images = Event::AgentImages((
        "s1".into(),
        vec![AgentImage {
            media_type: "image/png".into(),
            data: vec![0, 255],
            caption: None,
            filename: None,
        }],
    ));
    assert!(crate::compat::v010::event(&images).is_none());
    probe.instance.send_event(images);
    probe
        .instance
        .send_event(Event::AgentSessionGone("s1".into()));
    assert_eq!(probe.notification(), "gone s1");
    probe.instance.send_event(Event::ToolCalled(ToolCall {
        id: 42,
        tool: "view_media".into(),
        arguments: "{}".into(),
    }));
    match probe.next() {
        MessageKind::Call(HostCall::ToolRespond {
            call: 42, images, ..
        }) => {
            assert_eq!(images.len(), 1);
            assert_eq!(images[0].data, vec![0xff, 0xd8, 0xff]);
        }
        other => panic!("expected 0.10 tool images, got {other:?}"),
    }
}
