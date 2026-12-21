use flux_plugin::claude_remote::{RemoteCall, RemoteReply};
use gpui::App;

use crate::model::hub::handle;

/// A scenario's `hub:` step (`app/scenario.rs`): the call as a plugin would make it; the reply comes
/// back on the channel.
#[cfg(feature = "scenario")]
pub fn scenario_call(call: RemoteCall, cx: &mut App) -> std::sync::mpsc::Receiver<RemoteReply> {
    let (reply, replies) = std::sync::mpsc::channel();
    handle("scenario", call, reply, cx);
    replies
}
