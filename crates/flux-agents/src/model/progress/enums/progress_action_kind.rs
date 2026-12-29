/// What clicking an action button in the progress strip does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressActionKind {
    /// Answers an active session `Pending` request through the shared `cards` path.
    PendingOption { pending_id: String, index: usize },
    /// Answers a board/MCP question registered on the strip (at most once per question id).
    CustomOption { question_id: String, index: usize },
    /// Fires a custom strip action pushed via `ProgressOverride`.
    CustomAction(usize),
    /// Opens/restores a hidden board that has unread updates.
    ShowBoard,
    /// Leaves full-screen board placement and returns to the chat.
    ReturnToChat,
    /// Opens the strip's expandable drawer to answer the active question in narrow layouts.
    ExpandQuestion,
}
