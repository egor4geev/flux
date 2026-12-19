use flux_plugin::api::ui::{Message, MessagePart, RichSpan, RowAction};

/// The message offers the conversation's action (API 0.5): its own list names it, or it has none.
pub(in crate::plugins) fn offers(message: &Message, action: &RowAction) -> bool {
    message
        .actions
        .as_ref()
        .is_none_or(|ids| ids.contains(&action.id))
}

/// A message's text for Copy Text: its text, quotes and code, a part a line.
pub(in crate::plugins) fn message_text(message: &Message) -> String {
    let spans = |spans: &[RichSpan]| {
        spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<String>()
    };
    message
        .parts
        .iter()
        .filter_map(|part| match part {
            MessagePart::Text(text) | MessagePart::Quote(text) | MessagePart::Notice(text) => {
                Some(spans(text))
            }
            MessagePart::Code(code) => Some(code.text.clone()),
            MessagePart::Link(link) => Some(link.url.clone()),
            _ => None,
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::super::fixtures;
    use super::*;

    #[test]
    fn copy_joins_parts_and_message_actions_can_be_restricted() {
        let action = RowAction {
            id: "copy".into(),
            label: None,
            icon: None,
            tooltip: None,
            primary: false,
        };
        let mut message = fixtures::message("a", 1, 0);
        assert_eq!(message_text(&message), "one\ntwo");
        assert!(offers(&message, &action));
        message.actions = Some(Vec::new());
        assert!(!offers(&message, &action));
    }
}
