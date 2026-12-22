//! A plugin picked on disk, read but not installed yet.

use std::path::PathBuf;

use crate::api::CandidateKind;
use crate::registry::PluginEntry;

/// A plugin picked on disk, read but not installed yet.
#[derive(Debug)]
pub struct Candidate {
    pub entry: PluginEntry,
    /// What the user picked.
    pub path: PathBuf,
    pub kind: CandidateKind,
}
