//! A source file cut into words, strings and signs: enough to find what can be run in it. Comments
//! are dropped and strings are whole, so nothing inside them looks like code.

mod enums {
    pub(super) mod syntax;
    pub(super) mod token_kind;
}

mod structs {
    pub(super) mod source;
    pub(super) mod token;
}

mod implementations {
    pub(super) mod lexer;
    pub(super) mod pairs;
    pub(super) mod source;
    pub(super) mod strings;
    pub(super) mod unquote;
}

pub(in crate::model) use enums::syntax::Syntax;
pub(in crate::model) use enums::token_kind::TokenKind;
pub(in crate::model) use implementations::unquote::unquote;
pub(in crate::model) use structs::source::Source;
use structs::token::Token;
