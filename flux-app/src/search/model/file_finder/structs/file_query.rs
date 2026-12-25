/// A query of the file finder: what the path is matched against, and the place to go to in the file
/// (`main.rs:12:5`), counted from 1 as people write it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in crate::search) struct FileQuery {
    pub(in crate::search) path: String,
    pub(in crate::search) line: Option<usize>,
    pub(in crate::search) column: Option<usize>,
}
