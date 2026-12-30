use super::token::Token;

/// A text and its tokens. They go by number; one past the end is nothing of any kind.
pub(in crate::model) struct Source<'a> {
    pub(in crate::model::source) text: &'a str,
    pub(in crate::model::source) tokens: Vec<Token>,
    /// Where every line but the first starts.
    pub(in crate::model::source) lines: Vec<usize>,
}
