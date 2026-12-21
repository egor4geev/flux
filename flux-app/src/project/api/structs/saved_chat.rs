//! A chat to resume when the task opens again.

#[derive(Debug, Clone, PartialEq)]
pub struct SavedChat {
    /// The session's id: its transcript resumes it.
    pub session: String,
    pub title: String,
}
