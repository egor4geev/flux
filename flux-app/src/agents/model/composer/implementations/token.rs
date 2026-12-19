use crate::agents::model::composer::Token;

impl Token {
    pub(in crate::agents) fn range(&self) -> &std::ops::Range<usize> {
        match self {
            Token::Mention { range, .. } | Token::Command { range, .. } => range,
        }
    }

    pub(in crate::agents) fn query(&self) -> &str {
        match self {
            Token::Mention { query, .. } | Token::Command { query, .. } => query,
        }
    }
}
