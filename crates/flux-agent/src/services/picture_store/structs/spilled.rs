use std::path::PathBuf;

/// A picture in the cache: its file and size.
#[derive(Debug, PartialEq, Eq)]
pub struct Spilled {
    pub path: PathBuf,
    pub len: usize,
}
