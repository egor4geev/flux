//! Tabs saved together for a task.

use crate::project::api::{SavedChat, SavedTab};

/// The tabs a context keeps.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tabs {
    /// Documents and pictures, in order.
    pub files: Vec<SavedTab>,
    /// The active one among `files`.
    pub active: Option<usize>,
    /// Claude's chats in the editor's tabs.
    pub chats: Vec<SavedChat>,
    /// The session of the chat that was the active tab.
    pub active_chat: Option<String>,
}
