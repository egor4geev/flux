//! Commands `media:…` and `view_media` tool handler: API 0.10 probe coverage.

use flux_plugin_api::automation::{EventScope, Trigger};
use flux_plugin_api::conversation::{self, MessageTranscript, TranscriptState};
use flux_plugin_api::media::{self, StoryboardOptions};
use flux_plugin_api::tools::{self, ToolImage, ToolOutput};
use flux_plugin_api::{CommandContext, notify};

pub fn run(command: &str, context: &CommandContext) {
    let arg = context.argument.as_deref().unwrap_or("");
    match command {
        "audio" => {
            match media::decode_audio_16k(arg) {
                Ok(audio) => notify::info(&format!(
                    "audio: {} {} {}",
                    audio.sample_rate,
                    audio.duration_ms,
                    audio.pcm_le.len()
                )),
                Err(err) => notify::info(&format!("audio err: {err}")),
            };
        }
        "storyboard" => {
            match media::video_storyboard(arg, StoryboardOptions::default()) {
                Ok(board) => notify::info(&format!(
                    "storyboard: {} {}x{} {}",
                    board.frame_count,
                    board.width,
                    board.height,
                    board.jpeg.len()
                )),
                Err(err) => notify::info(&format!("storyboard err: {err}")),
            };
        }
        "outside" => {
            match media::decode_audio_16k(arg) {
                Ok(_) => notify::info("unexpectedly allowed"),
                Err(err) => notify::info(&err),
            };
        }
        "emit" => {
            let res = Trigger::new("new-message", "m-media-1")
                .origin_target("hidden:abc")
                .label("Hidden chat")
                .scope(EventScope::Private)
                .attach_image(
                    "image/jpeg",
                    vec![0xff, 0xd8, 0xff],
                    Some("Video note storyboard (4 frames, 0:12)"),
                )
                .emit();
            match res {
                Ok(()) => notify::info("emitted-media"),
                Err(err) => notify::info(&format!("emit err: {err}")),
            };
        }
        "transcript" => {
            conversation::transcripts(
                "chat",
                "feed",
                &[MessageTranscript {
                    message: "m1".into(),
                    state: TranscriptState::Ready,
                    text: Some("Привет!".into()),
                    action: "transcribe".into(),
                }],
            );
            conversation::clear_transcripts("chat", "feed", &["m1".into()]);
        }
        _ => {}
    }
}

pub fn handle_tool(call_id: u64) {
    tools::respond_with_images(
        call_id,
        ToolOutput::text("storyboard attached"),
        &[ToolImage {
            media_type: "image/jpeg".into(),
            data: vec![0xff, 0xd8, 0xff],
        }],
    );
}
