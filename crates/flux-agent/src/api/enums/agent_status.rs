use std::path::PathBuf;

use crate::{AuthMethod, EffortOption, ModeOption, ModelOption};

/// Result of [`AgentFactory::probe`] for an agent on this machine.
///
/// [`AgentFactory::probe`]: crate::AgentFactory::probe
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentStatus {
    /// CLI executable not found.
    Missing,
    /// CLI found, but user is not authenticated.
    SignedOut {
        executable: PathBuf,
        version: Option<String>,
        auth_methods: Vec<AuthMethod>,
    },
    /// Ready to start sessions.
    Ready {
        executable: PathBuf,
        version: String,
        account: Option<String>,
        tier: Option<String>,
        models: Vec<ModelOption>,
        modes: Vec<ModeOption>,
        efforts: Vec<EffortOption>,
    },
    /// Installed, but missing a runtime prerequisite (e.g. Git Bash for Claude on Windows).
    NeedsDependency {
        executable: PathBuf,
        message: String,
    },
    /// Executable found, but failed to answer or returned unexpected output.
    Failed(String),
}
