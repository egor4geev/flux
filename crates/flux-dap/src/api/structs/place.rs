use std::path::PathBuf;

/// A place in the code; line and column from 0.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
}
