use std::time::Instant;

use flux_plugin::claude_remote::{RemoteCall, RemoteEvent, RemoteReply};
use gpui::App;

use crate::agents::services::hub::handle;

// --- Scenarios ---

/// `FLUX_HUB_LOG=<file>`: every event the hub posts, a line each after the milliseconds since the
/// app started (scenarios check the flows and the pace).
#[cfg(feature = "scenario")]
pub(in crate::agents::services::hub) fn log_event(plugin: Option<&str>, event: &RemoteEvent) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let Some(path) = std::env::var_os("FLUX_HUB_LOG") else {
        return;
    };
    let ms = START.get_or_init(Instant::now).elapsed().as_millis();
    let summary = match event {
        RemoteEvent::Images { session, images } => {
            let items: Vec<String> = images
                .iter()
                .map(|img| {
                    format!(
                        "{}({}B, {:?})",
                        img.media_type,
                        img.data.len(),
                        img.filename.as_deref().unwrap_or("")
                    )
                })
                .collect();
            format!(
                "Images {{ session: {session:?}, count: {}, items: [{}] }}",
                images.len(),
                items.join(", ")
            )
        }
        other => format!("{other:?}"),
    };
    let line = match plugin {
        Some(plugin) => format!("{ms}\tTO {plugin} {summary}\n"),
        None => format!("{ms}\t{summary}\n"),
    };
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// A scenario's `hub:` step (`app/scenario.rs`): the call as a plugin would make it; the reply comes
/// back on the channel.
#[cfg(feature = "scenario")]
pub(crate) fn scenario_call(
    call: RemoteCall,
    cx: &mut App,
) -> std::sync::mpsc::Receiver<RemoteReply> {
    let (reply, replies) = std::sync::mpsc::channel();
    handle("scenario", call, reply, cx);
    replies
}
