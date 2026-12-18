//! What a plugin may do in a folder its `folders` permission lists.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FolderAccess {
    #[default]
    Read,
    Write,
}
