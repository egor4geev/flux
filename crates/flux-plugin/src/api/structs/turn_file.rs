//! A file a turn changed.

/// A file a turn changed.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnFile {
    /// Relative to the project when it is inside it; absolute otherwise.
    pub path: String,
    pub added: u32,
    pub removed: u32,
    pub created: bool,
}
