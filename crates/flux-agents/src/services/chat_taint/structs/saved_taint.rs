use serde::{Deserialize, Serialize};

use crate::api::TaintSource;

/// What the file of a chat has: whose it is, since the file's name is only a digest of it, and where
/// the text came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::services::chat_taint) struct SavedTaint {
    pub(in crate::services::chat_taint) project: String,
    pub(in crate::services::chat_taint) agent: String,
    /// The agent's own id of the conversation.
    pub(in crate::services::chat_taint) chat: String,
    pub(in crate::services::chat_taint) source: TaintSource,
}
