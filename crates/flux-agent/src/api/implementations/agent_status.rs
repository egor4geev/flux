use std::path::Path;

use crate::AgentStatus;

impl AgentStatus {
    pub fn is_ready(&self) -> bool {
        matches!(self, AgentStatus::Ready { .. })
    }

    pub fn executable(&self) -> Option<&Path> {
        match self {
            AgentStatus::SignedOut { executable, .. }
            | AgentStatus::Ready { executable, .. }
            | AgentStatus::NeedsDependency { executable, .. } => Some(executable.as_path()),
            AgentStatus::Missing | AgentStatus::Failed(_) => None,
        }
    }
}
