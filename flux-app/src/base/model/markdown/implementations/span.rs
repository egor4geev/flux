use crate::base::model::markdown::{Span, SpanStyle};

impl Span {
    /// Text without markup.
    pub fn plain(text: &str) -> Self {
        Span {
            text: text.to_string(),
            style: SpanStyle::default(),
            target: None,
        }
    }
}
