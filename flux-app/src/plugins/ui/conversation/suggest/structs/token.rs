use std::ops::Range;

/// The word at the caret that asks for suggestions.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::plugins::ui::conversation) struct Token {
    pub trigger: String,
    /// The word's characters: from the trigger to the word's end.
    pub range: Range<usize>,
    /// What is typed after the trigger, up to the caret.
    pub query: String,
}
