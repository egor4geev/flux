//! Something that goes along with a message to an agent (`agents::session`).

/// Something that goes along with a message (part 10.3): a chip in the field with its label, its
/// Markdown in the message ([`attachments_text`]) — a plugin's task, say.
///
/// [`attachments_text`]: crate::agents::session::attachments_text
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub label: String,
    pub markdown: String,
}
