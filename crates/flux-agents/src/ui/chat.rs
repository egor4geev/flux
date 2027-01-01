//! The chat of one Claude session: the conversation, the questions for the user and the task list,
//! the message field. It lives in an editor tab; closing the tab drops the view, not the session
//! (part «Пульт Claude»).
//!
//! A resumed session (the history, Flux restarting) shows "Loading…" while its transcript is read
//! and starts its process the first time its chat is drawn — in sight — not before.
//!
//! Part «Флаг страны»: the chat follows the country check itself (the banner of its field, the notes
//! of its conversation), and messages the check sends back go into the field in sight.

/// Structs, one per file.
mod structs {
    pub(super) mod agent_chat;
    pub(super) mod dragged_agent_chat;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_chat;
    mod board;
    mod board_annotations;
    mod board_header;
    mod board_layout;
    mod board_preview;
    #[cfg(feature = "scenario")]
    pub(super) mod board_scenario;
    mod dragged_agent_chat;
    pub(super) mod empty_chat;
    mod foreign_text;
    pub(super) mod frame;
    mod mailbox;
    pub(super) mod refresh;
}

pub use crate::api::AgentChatEvent;
pub(crate) use implementations::empty_chat::draft_screen;
use implementations::empty_chat::{over_scenery, render_loading, scenery};
use implementations::frame::frame;
use implementations::refresh::TICK;
use implementations::refresh::next_tick;
use implementations::refresh::without_entries;
pub use structs::agent_chat::AgentChat;
pub use structs::dragged_agent_chat::DraggedAgentChat;
