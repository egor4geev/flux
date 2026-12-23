use std::path::PathBuf;
use std::time::SystemTime;

use gpui::SharedString;

use crate::agents::console::SessionRef;
use crate::frame::ui::start_screen::ChatState;

/// A chat of the «Continue» list.
#[derive(Clone)]
pub(in crate::frame::ui::start_screen) struct ChatRow {
    pub root: Option<PathBuf>,
    pub chat: SessionRef,
    /// The session's id, to tell a live chat from its own record in the history.
    pub id: Option<String>,
    pub agent: String,
    pub title: SharedString,
    pub state: ChatState,
    pub at: Option<SystemTime>,
}
