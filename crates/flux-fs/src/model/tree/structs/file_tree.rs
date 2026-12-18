use std::collections::HashMap;
use std::path::PathBuf;

use crate::model::tree::Dir;

#[derive(Debug)]
pub struct FileTree {
    pub(in crate::model::tree) root: PathBuf,
    /// Directories that something is known about: read or expanded ones. The root is always present
    /// and always expanded.
    pub(in crate::model::tree) dirs: HashMap<PathBuf, Dir>,
}
