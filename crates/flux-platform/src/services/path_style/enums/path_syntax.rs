/// How a system spells paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStyle {
    /// macOS and Linux.
    Unix,
    Windows,
}
