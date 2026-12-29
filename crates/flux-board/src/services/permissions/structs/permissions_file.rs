use serde::{Deserialize, Serialize};

use super::stored_grant::StoredGrant;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::services::permissions) struct PermissionsFile {
    pub version: u64,
    #[serde(default)]
    pub grants: Vec<StoredGrant>,
}
