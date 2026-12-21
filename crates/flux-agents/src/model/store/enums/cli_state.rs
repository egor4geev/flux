use std::path::PathBuf;

/// Where the default agent's CLI stands for this window (mapped from [`AgentStatus`](flux_agent::AgentStatus)).
#[derive(Debug, Clone, PartialEq)]
pub enum CliState {
    /// Looking for it, asking its version and the sign-in.
    Checking,
    /// Not installed (nowhere on the search path).
    Missing,
    /// Installed, signed out.
    SignedOut {
        executable: PathBuf,
        version: Option<String>,
    },
    Ready {
        executable: PathBuf,
        version: String,
        /// The account's email.
        account: Option<String>,
    },
    /// It is there but doesn't answer as expected.
    Failed(String),
    /// Windows: installed, but a runtime dependency (e.g. Git Bash) is missing.
    NoGitBash,
}
