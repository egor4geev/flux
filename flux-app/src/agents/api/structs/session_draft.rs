//! The start of a session's message field (`agents::session`).

use crate::agents::api::Attachment;

/// The start of a session's message field: text, and attachments as chips (part 10.3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionDraft {
    pub prompt: Option<String>,
    pub attachments: Vec<Attachment>,
}
