use std::io;
use std::path::PathBuf;

/// A project written halfway: what this operation made, in the order it did.
#[derive(Debug)]
pub(crate) struct Unfinished {
    pub(crate) root: PathBuf,
    /// The file it stopped at, relative to the root.
    pub(crate) stopped_at: String,
    pub(crate) error: io::Error,
    /// The project's folder among them, unless it was there before.
    pub(in crate::project::services::new_project) folders: Vec<PathBuf>,
    /// The files with the texts they were given; the last may have only the start of its text.
    pub(in crate::project::services::new_project) files: Vec<(PathBuf, String)>,
}
