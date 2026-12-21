use std::path::PathBuf;

/// Where a ⌘-click in the output leads, already checked against the filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalLink {
    /// A file, with the 1-based line and column if the output had them.
    File {
        path: PathBuf,
        line: Option<u32>,
        column: Option<u32>,
    },
    Directory(PathBuf),
    Url(String),
}
