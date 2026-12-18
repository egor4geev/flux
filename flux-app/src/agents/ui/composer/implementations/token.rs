use crate::agents::ui::composer::Token;

impl Token {
    pub(in crate::agents::ui::composer) fn range(&self) -> &std::ops::Range<usize> {
        match self {
            Token::Mention { range, .. } | Token::Command { range, .. } => range,
        }
    }

    pub(in crate::agents::ui::composer) fn query(&self) -> &str {
        match self {
            Token::Mention { query, .. } | Token::Command { query, .. } => query,
        }
    }
}
