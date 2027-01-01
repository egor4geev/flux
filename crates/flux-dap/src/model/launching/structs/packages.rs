use std::path::{Path, PathBuf};

use serde_json::Value;

/// The packages of JavaScript in a project, as they are asked about.
pub(crate) struct Packages<'a> {
    /// The `package.json` of a folder.
    pub(crate) read: &'a dyn Fn(&Path) -> Option<Value>,
    /// The root of the workspace a folder is in; without one, the folder.
    pub(crate) root: &'a dyn Fn(&Path) -> PathBuf,
    /// The folders of the packages of a workspace, by its root.
    pub(crate) members: &'a dyn Fn(&Path) -> Vec<PathBuf>,
}
