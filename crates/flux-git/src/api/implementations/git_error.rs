use crate::GitError;
use std::{fmt, io};

impl GitError {
    /// git's whole message, for a dialog: hook output, the reason of a rejected push.
    pub fn details(&self) -> Option<&str> {
        match self {
            GitError::Failed { message, .. } if !message.is_empty() => Some(message),
            _ => None,
        }
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::NotInstalled => write!(f, "Git is not installed"),
            GitError::Failed { command, message } => {
                // The first meaningful line: "fatal: …", "error: …", "! [rejected] …".
                let line = message
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .unwrap_or("failed");
                write!(f, "{command}: {line}")
            }
            GitError::Canceled => write!(f, "Canceled"),
            GitError::NoUpstream(branch) => write!(f, "No tracked branch for {branch}"),
            GitError::Io(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for GitError {}

impl From<io::Error> for GitError {
    fn from(err: io::Error) -> Self {
        GitError::Io(err)
    }
}
