use std::path::PathBuf;

/// Sorts event paths into working tree changes and git directory changes.
pub(in crate::services::watch) struct Classifier {
    pub(in crate::services::watch) work_dir: PathBuf,
    pub(in crate::services::watch) git_dirs: Vec<PathBuf>,
    /// The same directories as FSEvents reports them (`/private/tmp/…` for `/tmp/…`).
    pub(in crate::services::watch) real: Vec<(PathBuf, PathBuf)>,
}
