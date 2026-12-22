//! A project Flux knows.

/// A project Flux knows: a recent one, or one open in a window.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteProject {
    /// Absolute.
    pub path: String,
    /// The folder's name.
    pub name: String,
    /// A window has it open.
    pub open: bool,
}
