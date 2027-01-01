//! What a Claude chat asks of the window (`agents::chat`).

use std::path::PathBuf;

/// What the chat asks of the window.
#[derive(Debug, Clone)]
pub enum AgentChatEvent {
    /// A subagent chat links back to a live or saved parent.
    OpenSession(crate::api::SessionRef),
    /// "Open Diff" on an edit card (the CLI's request id).
    OpenProposal(String),
    /// A file Claude read or changed, clicked in the conversation.
    OpenLocation(flux_editor::api::Location),
    /// A picture of the conversation clicked: the picture popup with the pictures of its message,
    /// the `index`th in sight.
    PreviewImages {
        pictures: Vec<flux_media_ui::image_view::ImageSource>,
        index: usize,
    },
    /// A generated or tool-returned image clicked: open directly in an `ImageView` editor tab.
    OpenImage(flux_media_ui::image_view::ImageSource),
    /// "Review" of the turn that ended at `turn`: the window with its changes, `path` in sight
    /// (`AgentChat::turn_review`).
    ReviewTurn {
        turn: flux_agent::EntryId,
        path: Option<PathBuf>,
    },
    /// A file compared with a text of Claude's edits (part 10.2: a turn's file, an edit's Diff).
    OpenCompare {
        path: PathBuf,
        left: flux_editor::diff_view::DiffSide,
        right: flux_editor::diff_view::DiffSide,
    },
    /// What came of an action on the conversation (a rollback): the notification center, Agents
    /// group.
    Notify(flux_base::notifications::Notification),
    /// A new chat with the same agent, model and mode: this one is closed to running by a text it
    /// has read.
    OpenCleanChat,
    /// User picked a different agent on a pre-start draft session.
    SwitchAgent(String),
}
