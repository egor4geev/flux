/// The exit code a failed command reported ("Exit code 101" at the start of its result).
/// How a command Claude ran in the background is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents::ui::transcript) enum BackgroundRun {
    Running,
    /// It ended with this exit code.
    Exited(i32),
    Failed,
    /// Stopped (by the user, or with the session).
    Stopped,
}
