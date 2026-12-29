/// Errors returned when loading, validating, resolving, or launching run configurations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    EmptyCommand,
    InvalidCommandSyntax(String),
    InvalidWorkingDir(String),
    InvalidToml(String),
    Io(String),
    SpawnFailed(String),
}
