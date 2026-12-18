use std::io;

/// Why a git command failed. `Display` is a short message for the status bar; [`GitError::details`]
/// is git's full output for a dialog (hook output, push rejections).
#[derive(Debug)]
pub enum GitError {
    /// No git on the machine.
    NotInstalled,
    /// git exited with an error: the command (`git commit`) and its stderr (or stdout, if stderr is
    /// empty), trimmed.
    Failed {
        command: String,
        message: String,
    },
    Canceled,
    /// The branch has no upstream to update from or pull (`main` without `origin/main`).
    NoUpstream(String),
    Io(io::Error),
}
