//! Why Flux can't replace itself: the answer of [`crate::install::can_install`].

use std::path::PathBuf;

/// Why Flux can't replace itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CannotInstall {
    /// Not running from a `.app` bundle (`cargo run`, a bare binary).
    NotBundled,
    /// The bundle's folder isn't writable by this user.
    ReadOnly(PathBuf),
    /// The bundle is on a read-only volume or translocated (run from the downloaded `.dmg`).
    Translocated,
}
