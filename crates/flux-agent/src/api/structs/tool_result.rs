use serde_json::Value;

use crate::{FileDiff, ImageAttachment};

#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    pub text: String,
    pub is_error: bool,
    pub images: Vec<ImageAttachment>,
    /// File diffs produced by this tool call (enables rollback and Commit changelist for both
    /// Claude and ACP agents).
    pub diffs: Vec<FileDiff>,
    /// Raw agent-specific structured output, when available — only the fields Flux reads
    /// ([`slim_tool_result`]).
    ///
    /// [`slim_tool_result`]: crate::session::slim_tool_result
    pub structured: Option<Value>,
}
