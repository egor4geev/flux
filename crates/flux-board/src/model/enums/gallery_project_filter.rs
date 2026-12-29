use std::path::PathBuf;

/// Selected value of the gallery's Project filter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum GalleryProjectFilter {
    #[default]
    All,
    /// Only shared boards (`project_path == None`).
    Shared,
    /// Boards of a specific project (matched by `path` when known, or `name` otherwise) plus shared boards.
    Project { path: Option<PathBuf>, name: String },
}
