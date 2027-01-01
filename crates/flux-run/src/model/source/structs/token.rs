use super::super::enums::token_kind::TokenKind;

pub(in crate::model::source) struct Token {
    pub(in crate::model::source) kind: TokenKind,
    /// Bytes of the text.
    pub(in crate::model::source) start: usize,
    pub(in crate::model::source) end: usize,
    /// Of an opening bracket, the token that closes it; the number of tokens when nothing does.
    pub(in crate::model::source) close: usize,
}
