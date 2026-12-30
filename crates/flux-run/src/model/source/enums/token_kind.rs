#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::model) enum TokenKind {
    /// A name, a keyword or a number.
    Word,
    /// A string, a character or a regular expression, from quote to quote.
    Text,
    /// Any other character; of `->` there are two.
    Sign(u8),
    /// A line of the C preprocessor.
    Directive,
}
