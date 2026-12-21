//! The health reported by rust-analyzer.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    Ok,
    /// Works with less: "Failed to discover workspace".
    Warning,
    /// Can't do its work: "Failed to load workspaces".
    Error,
}
