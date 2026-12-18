//! What a scan found.

use crate::api::ScanError;
use crate::registry::PluginEntry;

/// What a scan found.
#[derive(Debug, Default)]
pub struct Scan {
    /// One per id, in a stable order: bundled first, then by name.
    pub plugins: Vec<PluginEntry>,
    /// Folders that look like plugins but aren't readable: a broken manifest.
    pub errors: Vec<ScanError>,
}
