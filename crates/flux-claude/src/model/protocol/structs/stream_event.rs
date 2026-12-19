use crate::model::protocol::StreamKind;

/// A streaming event (a raw Anthropic streaming event inside).
#[derive(Debug, Clone, PartialEq)]
pub struct StreamEvent {
    pub parent_tool_use_id: Option<String>,
    pub kind: StreamKind,
}
