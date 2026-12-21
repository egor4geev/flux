use crate::api::Health;

/// rust-analyzer's `experimental/serverStatus` (part 10.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerStatus {
    pub health: Health,
    /// Nothing in progress: the project is loaded (or failed to load) and analysed.
    pub quiescent: bool,
    /// Why the health isn't ok, as the server says it (Markdown, maybe several lines).
    pub message: Option<String>,
}
