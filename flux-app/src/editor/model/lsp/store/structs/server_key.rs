use std::path::PathBuf;

/// Which server: the config and the workspace root (the popup's and the notifications' actions
/// name a server so).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ServerKey {
    pub(crate) name: String,
    pub(crate) root: PathBuf,
}
