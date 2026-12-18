#[derive(Debug, Clone)]
pub(in crate::model::translate) enum StreamSlot {
    Text,
    Thinking,
    Tool { tool_use_id: String, name: String },
}
