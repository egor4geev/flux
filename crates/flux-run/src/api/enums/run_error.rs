/// Errors returned when loading, validating, resolving, or launching run configurations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    EmptyCommand,
    InvalidCommandSyntax(String),
    /// Some of the command's tests were asked for, and it isn't known how to name them to it.
    TestsNotSelectable,
    InvalidWorkingDir(String),
    InvalidToml(String),
    Io(String),
    SpawnFailed(String),
}
