/// A button under a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WayOut {
    /// The same once more: what was missing is installed on the way.
    TryAgain,
    /// The window of run configurations.
    EditConfiguration,
    /// The project's `.flux/debug.toml`.
    OpenSettings,
}
