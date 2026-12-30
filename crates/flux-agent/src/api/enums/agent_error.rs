use std::io;

/// Errors returned by [`AgentFactory`] and [`AgentConnection`] operations.
///
/// [`AgentFactory`]: crate::AgentFactory
/// [`AgentConnection`]: crate::AgentConnection
#[derive(Debug)]
pub enum AgentError {
    /// The agent executable could not be found.
    NotInstalled,
    /// The user is not signed in to this agent.
    AuthRequired,
    /// The agent does not support this operation.
    Unsupported(&'static str),
    /// An operation was cancelled by a stop flag (e.g. country guard blocked the agent).
    Stopped,
    /// The agent has nothing under the conversation's id: it was never saved, or it is deleted.
    NoConversation(String),
    /// The agent did not respond within the timeout.
    Timeout(String),
    Io(io::Error),
    Protocol(String),
    Other(String),
}
