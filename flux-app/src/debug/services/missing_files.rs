//! The files of breakpoints on the disk.

use std::collections::HashSet;
use std::path::PathBuf;

/// Those of `paths` that are no more: a breakpoint outlives its file, when it goes away behind
/// Flux's back.
pub(in crate::debug) fn missing(paths: Vec<PathBuf>) -> HashSet<PathBuf> {
    paths.into_iter().filter(|path| !path.is_file()).collect()
}
