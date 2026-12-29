use serde::{Deserialize, Serialize};

use crate::NetworkGrant;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::services::permissions) struct StoredGrant {
    pub scope_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_key: Option<String>,
    pub content_hash: String,
    pub grant: NetworkGrant,
}
