use std::path::Path;

use flux_agent::AgentStatus;

use crate::agents::model::store::CliState;

impl CliState {
    /// The executable path, when one was found.
    pub fn executable(&self) -> Option<&Path> {
        match self {
            CliState::SignedOut { executable, .. } | CliState::Ready { executable, .. } => {
                Some(executable.as_path())
            }
            _ => None,
        }
    }

    pub fn from_status(status: AgentStatus) -> Self {
        match status {
            AgentStatus::Missing => CliState::Missing,
            AgentStatus::SignedOut {
                executable,
                version,
                ..
            } => CliState::SignedOut {
                executable,
                version,
            },
            AgentStatus::Ready {
                executable,
                version,
                account,
                ..
            } => CliState::Ready {
                executable,
                version,
                account,
            },
            AgentStatus::NeedsDependency { .. } => CliState::NoGitBash,
            AgentStatus::Failed(err) => CliState::Failed(err),
        }
    }
}
