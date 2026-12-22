/// What a link points to, as written in the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    Url(String),
    /// A path with an optional 1-based line and column; not yet checked against the filesystem
    /// ([`resolve`](crate::paths::resolve)).
    Path {
        path: String,
        line: Option<u32>,
        column: Option<u32>,
    },
}
