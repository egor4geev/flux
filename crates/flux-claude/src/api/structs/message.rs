//! An `assistant` or a `user` frame of the CLI.

use serde_json::Value;

use crate::protocol::Block;

/// An `assistant` or a `user` frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Message {
    pub uuid: Option<String>,
    /// The Agent call whose subagent sent this message; none — the main conversation.
    pub parent_tool_use_id: Option<String>,
    /// The API message id (assistant): the blocks of one message share it.
    pub message_id: Option<String>,
    pub content: Vec<Block>,
    /// The tool's own result object (`tool_use_result`): an edit's patch and original text, a
    /// command's stdout…
    pub tool_use_result: Option<Value>,
    /// The turn was interrupted: the text is cut short.
    pub aborted: bool,
    /// Why a request failed: "rate_limit", "authentication_failed", "billing_error"…
    pub error: Option<String>,
    /// A local slash command's reply (`/usage`, `/context`, `/compact`): model "<synthetic>".
    pub synthetic: bool,
    /// An echo of a message the host sent (`--replay-user-messages`).
    pub replay: bool,
    /// The compaction summary and other messages the CLI makes up.
    pub is_meta: bool,
    /// Tool calls of this message that didn't run, with why (`tool_result_meta`):
    /// "user-rejected", "permission-rule".
    pub non_executed: Vec<(String, String)>,
    /// The whole frame: extras of local commands (`usage_report`, `context_usage`).
    pub raw: Value,
}
