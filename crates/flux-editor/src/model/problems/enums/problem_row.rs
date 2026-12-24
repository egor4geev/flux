use std::path::Path;
use std::sync::Arc;

/// A row of the panel's list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ProblemRow {
    /// A file's heading.
    File(Arc<Path>),
    /// A problem of the file, by its place among them.
    Problem(Arc<Path>, usize),
}
