use crate::base::model::markdown::SpanStyle;

/// A piece of text with one style; a paragraph is a sequence of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: SpanStyle,
    /// A link's target (`[text](target)`, `<target>`): a web link opens when clicked.
    pub target: Option<String>,
}
