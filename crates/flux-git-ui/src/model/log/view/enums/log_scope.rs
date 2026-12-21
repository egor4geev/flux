/// What a log shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogScope {
    /// The repository's log, with the graph and the filters.
    All,
    /// A file's history (relative path, as HEAD has it).
    File { path: String },
    /// The history of lines `start..=end` (1-based) of a file.
    Lines { path: String, start: u32, end: u32 },
}
