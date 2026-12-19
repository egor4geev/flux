//! The code a request is about.

/// The code a request is about: the file as the CLI reads it (relative to the project root,
/// absolute outside it) and its lines (1-based, inclusive); `None` — the whole file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub path: String,
    pub lines: Option<(usize, usize)>,
}
