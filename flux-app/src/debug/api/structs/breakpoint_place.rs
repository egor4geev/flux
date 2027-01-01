use std::path::PathBuf;

/// A line of a file that has a breakpoint, or may have one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BreakpointPlace {
    pub(crate) path: PathBuf,
    /// From 0.
    pub(crate) line: usize,
}
