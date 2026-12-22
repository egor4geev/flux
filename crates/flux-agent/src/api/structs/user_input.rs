use crate::{ImageAttachment, Priority};

/// What the user sends in a message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserInput {
    pub text: String,
    pub images: Vec<ImageAttachment>,
    /// While a turn is running: `None` queues/steers according to the agent; `Now` interrupts.
    pub priority: Option<Priority>,
}
