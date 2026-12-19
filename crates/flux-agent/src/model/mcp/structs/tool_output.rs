use crate::types::ImageAttachment;

/// Result returned from a Flux or plugin tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    pub text: String,
    /// Optional image blocks returned alongside `text` (MCP `image` content items, plugin API 0.10).
    pub images: Vec<ImageAttachment>,
    pub is_error: bool,
}
