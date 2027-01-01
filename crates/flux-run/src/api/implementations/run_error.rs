use std::fmt;

use super::super::enums::run_error::RunError;

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCommand => write!(f, "Run command is empty"),
            Self::InvalidCommandSyntax(msg) => write!(f, "Invalid command syntax: {msg}"),
            Self::TestsNotSelectable => write!(f, "The command can't run single tests"),
            Self::InvalidWorkingDir(msg) => write!(f, "Invalid working directory: {msg}"),
            Self::InvalidToml(msg) => write!(f, "Invalid .flux/run.toml: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
            Self::SpawnFailed(msg) => write!(f, "Failed to start process: {msg}"),
        }
    }
}

impl std::error::Error for RunError {}
