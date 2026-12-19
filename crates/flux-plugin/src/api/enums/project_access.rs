//! What a plugin may do in the project (the manifest's `project` permission).

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectAccess {
    #[default]
    None,
    Read,
    Write,
}
