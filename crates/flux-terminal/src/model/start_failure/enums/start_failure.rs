use std::path::PathBuf;

/// Why the shell (or a command) of a new terminal didn't start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StartFailure {
    /// The folder it would start in is gone.
    NoFolder(PathBuf),
    /// There is no such program.
    NoProgram(String),
    /// The program may not be run.
    NotAllowed(String),
    /// Whatever else the system says.
    Other(String),
}
