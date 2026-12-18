use std::path::PathBuf;

use globset::GlobMatcher;
use lsp_types::WatchKind;

/// One watcher of a registration.
#[derive(Debug)]
pub(in crate::services::watch) struct Watcher {
    pub(in crate::services::watch) glob: GlobMatcher,
    /// A relative pattern's base: the glob is matched against the path under it.
    pub(in crate::services::watch) base: Option<PathBuf>,
    /// A string pattern that isn't absolute (`**/*.go`): matched against the path under the
    /// workspace root as well as the absolute path.
    pub(in crate::services::watch) relative: bool,
    pub(in crate::services::watch) kind: WatchKind,
}
