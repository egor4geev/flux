use std::path::PathBuf;

/// A folder of the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace::path_bar) struct Crumb {
    pub(in crate::workspace::path_bar) name: String,
    /// The folder a click shows in the tree; none outside the project.
    pub(in crate::workspace::path_bar) dir: Option<PathBuf>,
}
