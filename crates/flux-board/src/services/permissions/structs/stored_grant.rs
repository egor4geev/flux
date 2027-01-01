use serde::{Deserialize, Serialize};

/// One site the user always allows for one board or for every board. The board and the chat are
/// opaque hashes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::services::permissions) struct StoredGrant {
    pub scope_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_key: Option<String>,
    pub site: String,
}
