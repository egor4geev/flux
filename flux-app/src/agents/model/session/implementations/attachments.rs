use crate::agents::api::Attachment;

/// The attachments as the agent reads them, before the message: each in a tag named by its label.
pub fn attachments_text(attachments: &[Attachment]) -> String {
    attachments
        .iter()
        .map(|attachment| {
            format!(
                "<attachment name=\"{}\">\n{}\n</attachment>",
                attachment.label.replace('"', "'"),
                attachment.markdown.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A message with its attachments in front.
pub fn with_attachments(attachments: &[Attachment], message: &str) -> String {
    let attachments = attachments_text(attachments);
    match (attachments.is_empty(), message.trim().is_empty()) {
        (true, _) => message.to_string(),
        (false, true) => attachments,
        (false, false) => format!("{attachments}\n\n{message}"),
    }
}
