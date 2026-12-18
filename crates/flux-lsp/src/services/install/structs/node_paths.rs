use std::path::PathBuf;

/// Where a Node.js distribution keeps its programs.
pub(in crate::services::install) struct NodePaths {
    pub(in crate::services::install) node: PathBuf,
    pub(in crate::services::install) npm_cli: PathBuf,
    /// The folder of `node` (and `npm`), first in an npm server's `PATH`.
    pub(in crate::services::install) bin: PathBuf,
}
