//! A group of Claude's steps, as the chat groups them.

/// A group of Claude's steps, as the chat groups them: «Прочитал 4 файла · искал env_override».
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteSteps {
    /// The group within the session: the same while the group grows.
    pub group: u64,
    pub summary: String,
    /// One line per step: «src/config.rs», «env_override — 3 файла».
    pub lines: Vec<String>,
    /// The group ended: Claude wrote, asked or finished after it.
    pub done: bool,
}
