use flux_plugin::catalog::IndexEntry;

/// What the banner offers for a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub entry: IndexEntry,
    /// "*.rs" or the file name ("Dockerfile"): what «Ignore» remembers.
    pub kind: String,
    /// The language's name ("Rust").
    pub language: String,
}
