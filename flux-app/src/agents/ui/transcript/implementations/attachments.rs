use crate::agents::ui::transcript::{AttachmentBlock, edge_mentions};

const ATTACHMENT_OPEN: &str = "<attachment name=\"";

const ATTACHMENT_CLOSE: &str = "</attachment>";

/// The attachment blocks at the start of a message, and the text after them.
pub(crate) fn leading_attachments(text: &str) -> (Vec<AttachmentBlock<'_>>, &str) {
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(after) = rest.trim_start().strip_prefix(ATTACHMENT_OPEN) {
        let Some(quote) = after.find('"') else {
            break;
        };
        let Some(body) = after[quote + 1..].strip_prefix('>') else {
            break;
        };
        let Some(end) = body.find(ATTACHMENT_CLOSE) else {
            break;
        };
        blocks.push(AttachmentBlock {
            label: &after[..quote],
            text: body[..end].trim(),
        });
        rest = &body[end + ATTACHMENT_CLOSE.len()..];
    }
    if blocks.is_empty() {
        return (blocks, text);
    }
    (blocks, rest.trim_start())
}

/// The bubble's text of a user's message: without a plugin's attachments and the mentions at its
/// ends (they are chips) — what the bubble shows and ⌘F searches.
pub(crate) fn bubble_text(text: &str) -> &str {
    edge_mentions(leading_attachments(text).1).1
}

/// The start of an attachment's text for its chip's tooltip.
pub(in crate::agents::ui::transcript) fn attachment_preview(text: &str) -> String {
    const MAX_LINES: usize = 12;
    const MAX_CHARS: usize = 600;
    let mut preview = String::new();
    for (index, line) in text.lines().enumerate() {
        if index == MAX_LINES || preview.chars().count() + line.chars().count() > MAX_CHARS {
            preview.push('…');
            break;
        }
        if index > 0 {
            preview.push('\n');
        }
        preview.push_str(line);
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugins_attachments_become_chips() {
        // As `agents::session::with_attachments` sends them: blocks, a blank line, the message.
        let message = "<attachment name=\"TRACK-142\">\n# Fix the sign-in\n\nSteps…\n</attachment>\n\n\
                       <attachment name=\"TRACK-7\">\nParent\n</attachment>\n\n@src/a.rs what now?";
        let (blocks, rest) = leading_attachments(message);
        let labels: Vec<&str> = blocks.iter().map(|block| block.label).collect();
        assert_eq!(labels, ["TRACK-142", "TRACK-7"]);
        assert_eq!(blocks[0].text, "# Fix the sign-in\n\nSteps…");
        assert_eq!(rest, "@src/a.rs what now?");
        assert_eq!(bubble_text(message), "what now?");
        // Only attachments: no bubble.
        let (blocks, rest) = leading_attachments("<attachment name=\"A\">\nx\n</attachment>");
        assert_eq!(blocks.len(), 1);
        assert_eq!(rest, "");
        // Not an attachment block at the start, or an unclosed one: the text as it is.
        let text = "Look at <attachment name=\"A\">x</attachment>";
        assert_eq!(leading_attachments(text), (Vec::new(), text));
        let text = "<attachment name=\"A\">never closed";
        assert_eq!(leading_attachments(text), (Vec::new(), text));
    }

    #[test]
    fn an_attachments_tooltip_is_its_start() {
        assert_eq!(attachment_preview("a\nb"), "a\nb");
        let long: String = (0..20).map(|n| format!("line {n}\n")).collect();
        let preview = attachment_preview(&long);
        assert_eq!(preview.lines().count(), 12);
        assert!(preview.ends_with('…'));
    }
}
