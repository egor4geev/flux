//! The newest release of a channel: what [`crate::latest`] returns.

use crate::manifest::Manifest;

/// The newest release of a channel and whether it's newer than this build.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub manifest: Manifest,
    /// Newer than [`crate::current_version`] and has files for this platform.
    pub is_update: bool,
}
