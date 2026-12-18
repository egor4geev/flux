//! API 0.10 tests: `media` host decoding & sandbox, `automation.emit-scoped-with-media`,
//! `tools.respond-with-images`, and `ui.conversation-transcript`.

use std::path::Path;

use serde_json::Map;

use crate::api::events::Event;
use crate::api::tools::ToolCall;
use crate::api::ui::TranscriptState;
use crate::automation::{AutomationCall, EventScope};
use crate::runtime::{HostCall, MessageKind};
use crate::services::tests::{palette, probe_manifest, start, with_argument};

#[test]
fn media_sandbox_and_api_0_10_calls_work() {
    let extra = "\
[[triggers]]
id = \"new-message\"
title = \"New Message\"
source = \"other-person\"

[[tool-windows]]
id = \"chat\"
title = \"Chat\"
location = \"editor\"
";
    let Some(entry) = probe_manifest(
        "test.media10",
        "project = \"none\"",
        &[
            "media:audio",
            "media:storyboard",
            "media:outside",
            "media:emit",
            "media:transcript",
        ],
        extra,
    ) else {
        return;
    };

    // Copy real fixtures into the plugin's own data_dir so `media` allows them.
    let data_dir = crate::paths::data_dir("test.media10");
    std::fs::create_dir_all(&data_dir).unwrap();
    let media_fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../flux-media/tests/fixtures");
    let voice_dst = data_dir.join("voice.ogg");
    let video_dst = data_dir.join("tiny.mp4");
    std::fs::copy(media_fixtures.join("voice.ogg"), &voice_dst).unwrap();
    std::fs::copy(media_fixtures.join("tiny.mp4"), &video_dst).unwrap();

    let mut probe = start(entry, None, Map::new());

    // 1. `media.decode-audio-16k` inside plugin data dir succeeds.
    probe
        .instance
        .run_command("media:audio", with_argument(&voice_dst.to_string_lossy()));
    let title = probe.notification();
    assert!(title.starts_with("audio: 16000 "), "{title}");

    // 2. `media.video-storyboard` inside plugin data dir succeeds on macOS/Windows.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        probe.instance.run_command(
            "media:storyboard",
            with_argument(&video_dst.to_string_lossy()),
        );
        let title = probe.notification();
        assert!(title.starts_with("storyboard: "), "{title}");
    }

    // 3. Sandbox rejects files outside plugin folders (canonicalized so there are no `..` segments).
    let outside = media_fixtures
        .join("voice.ogg")
        .canonicalize()
        .expect("canonicalize outside fixture");
    probe
        .instance
        .run_command("media:outside", with_argument(&outside.to_string_lossy()));
    let title = probe.notification();
    assert!(title.contains("outside"), "{title}");

    // 4. `automation.emit-scoped-with-media` carries RAM attachments.
    probe.instance.run_command("media:emit", palette());
    match probe.next() {
        MessageKind::Call(HostCall::Automation {
            call: AutomationCall::Emit(ev),
            ..
        }) => {
            assert_eq!(ev.scope, EventScope::Private);
            assert_eq!(ev.attachments.len(), 1);
            assert_eq!(ev.attachments[0].media_type, "image/jpeg");
            assert_eq!(ev.attachments[0].data, vec![0xff, 0xd8, 0xff]);
            assert_eq!(
                ev.attachments[0].caption.as_deref(),
                Some("Video note storyboard (4 frames, 0:12)")
            );
        }
        other => panic!("expected Automation::Emit with media, got {other:?}"),
    }
    assert_eq!(probe.notification(), "emitted-media");

    // 5. `tools.respond-with-images` delivers image bytes alongside tool output.
    probe.instance.send_event(Event::ToolCalled(ToolCall {
        id: 42,
        tool: "view_media".into(),
        arguments: "{}".into(),
    }));
    match probe.next() {
        MessageKind::Call(HostCall::ToolRespond {
            call: 42,
            output,
            images,
        }) => {
            assert_eq!(output.text, "storyboard attached");
            assert_eq!(images.len(), 1);
            assert_eq!(images[0].media_type, "image/jpeg");
            assert_eq!(images[0].data, vec![0xff, 0xd8, 0xff]);
        }
        other => panic!("expected ToolRespond with images, got {other:?}"),
    }

    // 6. `ui.conversation-transcript` and `conversation-transcript-clear`.
    probe.instance.run_command("media:transcript", palette());
    match probe.next() {
        MessageKind::Call(HostCall::ConversationTranscript {
            window,
            element,
            items,
        }) => {
            assert_eq!(window, "chat");
            assert_eq!(element, "feed");
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].message, "m1");
            assert_eq!(items[0].state, TranscriptState::Ready);
            assert_eq!(items[0].text.as_deref(), Some("Привет!"));
        }
        other => panic!("expected ConversationTranscript, got {other:?}"),
    }
    match probe.next() {
        MessageKind::Call(HostCall::ConversationTranscriptClear {
            window,
            element,
            messages,
        }) => {
            assert_eq!(window, "chat");
            assert_eq!(element, "feed");
            assert_eq!(messages, vec!["m1"]);
        }
        other => panic!("expected ConversationTranscriptClear, got {other:?}"),
    }
}
