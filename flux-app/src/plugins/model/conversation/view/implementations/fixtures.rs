use flux_plugin::api::ui::{Message, MessagePart, RichSpan};

/// Builds a plain span for windowless feed tests.
pub(super) fn span(text: &str) -> RichSpan {
    RichSpan {
        text: text.into(),
        bold: false,
        italic: false,
        underline: false,
        strikethrough: false,
        code: false,
        spoiler: false,
        highlight: false,
        link: None,
    }
}

/// Builds a two-part incoming message for windowless feed tests.
pub(super) fn message(id: &str, order: u64, date: i64) -> Message {
    Message {
        id: id.into(),
        order,
        date,
        outgoing: false,
        author: None,
        edited: false,
        delivery: None,
        forwarded: None,
        reply: None,
        parts: vec![
            MessagePart::Text(vec![span("one")]),
            MessagePart::Text(vec![span("two")]),
        ],
        reactions: vec![],
        actions: None,
        views: None,
        topic: None,
        sponsored: None,
        keyboard: vec![],
    }
}
