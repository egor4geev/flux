use std::path::PathBuf;

/// What changed in [`Session`](crate::session::Session) after applying an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Entries,
    Status,
    PendingAdded(String),
    PendingRemoved(String),
    TurnFinished { is_error: bool },
    Idle,
    Title,
    Info,
    Limits,
    Context,
    Tasks,
    Background,
    Queue,
    FilesChanged(Vec<PathBuf>),
    Exited,
}
