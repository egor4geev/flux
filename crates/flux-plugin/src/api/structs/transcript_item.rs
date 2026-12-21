//! A message of the conversation.

/// A message of the conversation: what was said last, for a topic's start.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptItem {
    /// The user's message (true) or Claude's.
    pub user: bool,
    /// Markdown.
    pub text: String,
}
