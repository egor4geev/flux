//! A real 0.11 component runs next to 0.12: its commands and its events, the agents' images too.

use serde_json::Map;

use crate::api::agent_remote::AgentImage;
use crate::api::events::Event;
use crate::services::tests::{plugin_folder, start};

#[test]
fn a_0_11_plugin_gets_the_events_as_they_are() {
    let entry = plugin_folder(
        "test.v011",
        "0.11",
        include_bytes!("../../../../tests/fixtures/probe-0.11.wasm"),
        "project = \"none\"",
        &[],
        "",
    );
    let mut probe = start(entry, None, Map::new());
    assert_eq!(probe.run("hello"), "hello");
    probe.instance.send_event(Event::AgentImages((
        "s1".into(),
        vec![AgentImage {
            media_type: "image/png".into(),
            data: vec![0, 255],
            caption: None,
            filename: None,
        }],
    )));
    probe
        .instance
        .send_event(Event::AgentSessionGone("s1".into()));
    let mut told = Vec::new();
    while told.last().is_none_or(|text| text != "gone s1") {
        told.push(probe.notification());
    }
}
