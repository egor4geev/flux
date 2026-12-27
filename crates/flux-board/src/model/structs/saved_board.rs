use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Persisted state of one board page inside a chat session (no WebKit state, no pending questions).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedBoard {
    pub id: String,
    pub title: String,
    pub html: String,
    #[serde(default)]
    pub data: Value,
}
