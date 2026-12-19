/// Where a saved session's conversation is (release 0.9.0, «lazy chats»): a chat restored at
/// start reads its transcript only when first shown, and one out of sight for long lets it go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HistoryState {
    /// In memory (or there is nothing saved to read: a new session).
    InMemory,
    /// On disk only: read when the chat is shown or something needs the conversation.
    OnDisk,
    /// Being read.
    Reading,
}
