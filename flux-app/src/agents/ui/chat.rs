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
    pub(super) mod claude_chat;
    pub(super) mod dragged_claude_chat;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod claude_chat;
    mod dragged_claude_chat;
    pub(super) mod empty_chat;
    pub(super) mod refresh;
}

pub(crate) use crate::agents::api::ClaudeChatEvent;
pub(crate) use implementations::empty_chat::draft_screen;
use implementations::empty_chat::render_no_agents;
use implementations::refresh::TICK;
use implementations::refresh::next_tick;
use implementations::refresh::without_entries;
pub use structs::claude_chat::ClaudeChat;
pub use structs::dragged_claude_chat::DraggedClaudeChat;
