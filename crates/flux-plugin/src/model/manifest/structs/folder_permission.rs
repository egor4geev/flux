use serde::Deserialize;

use crate::api::FolderAccess;

/// A folder outside the project the plugin may read or write.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderPermission {
    /// As the manifest says it: "~/.config/gh" (in the home folder) or an absolute path.
    pub path: String,
    #[serde(default)]
    pub access: FolderAccess,
}
