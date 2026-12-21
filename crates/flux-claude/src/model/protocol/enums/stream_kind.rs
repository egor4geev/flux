use crate::model::protocol::BlockStart;

#[derive(Debug, Clone, PartialEq)]
pub enum StreamKind {
    MessageStart {
        message_id: String,
    },
    BlockStart {
        index: usize,
        block: BlockStart,
    },
    TextDelta {
        index: usize,
        text: String,
    },
    ThinkingDelta {
        index: usize,
        text: String,
    },
    /// A piece of a tool call's input JSON.
    InputDelta {
        index: usize,
        json: String,
    },
    BlockStop {
        index: usize,
    },
    MessageDelta {
        stop_reason: Option<String>,
    },
    MessageStop,
    Other,
}
