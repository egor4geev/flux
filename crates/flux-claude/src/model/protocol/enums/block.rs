use serde_json::Value;

use crate::model::protocol::Image;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(String),
    /// Thinking: summarized text with `--thinking-display summarized`, otherwise empty.
    Thinking(String),
    RedactedThinking,
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    ToolResult {
        tool_use_id: String,
        text: String,
        images: Vec<Image>,
        is_error: bool,
    },
    Image(Image),
    Other(Value),
}
