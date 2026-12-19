use lsp_types::MessageType;

/// Where a line of the log comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
    /// The server's stderr.
    Stderr,
    /// `window/logMessage` or `window/showMessage`, by its type.
    Message(MessageType),
    /// Flux itself: started, the server's status, exited.
    Flux,
}
