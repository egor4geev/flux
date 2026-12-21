//! What a Claude chat asks of the window (`agents::chat`).

use std::path::PathBuf;

/// What the chat asks of the window.
#[derive(Debug, Clone)]
pub enum ClaudeChatEvent {
    /// "Open Diff" on an edit card (the CLI's request id).
    OpenProposal(String),
    /// A file Claude read or changed, clicked in the conversation.
    OpenLocation(crate::editor::api::Location),
    /// A picture of the conversation clicked: the picture popup with the pictures of its message,
    /// the `index`th in sight.
    PreviewImages {
        pictures: Vec<crate::media::image_view::ImageSource>,
        index: usize,
    },
    /// A generated or tool-returned image clicked: open directly in an `ImageView` editor tab.
    OpenImage(crate::media::image_view::ImageSource),
    /// A file compared with a text of Claude's edits (part 10.2: a turn's Review, an edit's Diff).
    OpenCompare {
        path: PathBuf,
        left: crate::editor::diff_view::DiffSide,
        right: crate::editor::diff_view::DiffSide,
    },
    /// What came of an action on the conversation (a rollback): the notification center, Agents
    /// group.
    Notify(crate::base::notifications::Notification),
    /// User picked a different agent on a pre-start draft session.
    SwitchAgent(String),
}
