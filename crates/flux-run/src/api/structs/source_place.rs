use std::path::PathBuf;

/// A place in a file; line and column from 1.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SourcePlace {
    pub path: PathBuf,
    pub line: Option<u32>,
    pub column: Option<u32>,
}
