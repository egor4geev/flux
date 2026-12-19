//! The plugin store's window actions, dialogs, editor requests and status bar items.

/// The structs, one per file.
mod structs {
    pub(super) mod open_reply;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod editor_requests;
    mod open_reply;
    pub(super) mod status_items;
    pub(super) mod workspace_requests;
}

pub(crate) use implementations::editor_requests::*;
pub(crate) use implementations::status_items::status_bar_items;
pub use implementations::workspace_requests::workspace_actions;
pub(crate) use implementations::workspace_requests::{ask_pending, handle_call};
use structs::open_reply::OpenReply;
