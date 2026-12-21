//! A folder that looks like a plugin but can't be read.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanError {
    pub path: PathBuf,
    pub message: String,
}
