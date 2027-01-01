use std::fmt;
use std::io;

use crate::AgentError;

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentError::NotInstalled => f.write_str("Agent CLI is not installed."),
            AgentError::AuthRequired => f.write_str("Sign in is required."),
            AgentError::Unsupported(what) => write!(f, "Not supported by this agent: {what}."),
            AgentError::Stopped => f.write_str("Stopped."),
            AgentError::NoConversation(msg)
            | AgentError::Timeout(msg)
            | AgentError::Protocol(msg)
            | AgentError::Other(msg) => f.write_str(msg),
            AgentError::Io(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for AgentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AgentError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for AgentError {
    fn from(err: io::Error) -> Self {
        AgentError::Io(err)
    }
}
