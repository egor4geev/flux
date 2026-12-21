/// The result of the walk.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalkSummary {
    /// How many files were yielded.
    pub files: usize,
    /// Stopped at [`MAX_FILES`](crate::MAX_FILES).
    pub truncated: bool,
    /// Stopped by the cancellation flag.
    pub cancelled: bool,
}
