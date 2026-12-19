/// What to search for. Without `regex` the text is matched literally; with `whole_word`, a match
/// must not continue a word on either the left or the right (as with `rg -w`: the pattern `->` is
/// also searched as a "whole word").
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SearchQuery {
    pub text: String,
    /// Without it, case is ignored, including for Cyrillic.
    pub case_sensitive: bool,
    pub whole_word: bool,
    /// A regular expression in the syntax of the `regex` crate (as in ripgrep).
    pub regex: bool,
}
