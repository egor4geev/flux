use crate::agents::ui::composer::Token;

/// A path as a mention writes it: quoted when it has spaces.
pub(in crate::agents::ui::composer) fn mention_path(path: &str) -> String {
    if path.chars().any(char::is_whitespace) {
        format!("\"{path}\"")
    } else {
        path.to_string()
    }
}

/// The word at `caret` (a character index), if it is a mention or a command being typed: from its
/// `@` (at a word's start) or its `/` (at the message's start) to the end of the word; the query
/// is what is typed before the caret.
pub(in crate::agents::ui::composer) fn token_at(text: &str, caret: usize) -> Option<Token> {
    let chars: Vec<char> = text.chars().collect();
    let caret = caret.min(chars.len());
    let mut start = caret;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let mut end = caret;
    while end < chars.len() && !chars[end].is_whitespace() {
        end += 1;
    }
    let first = *chars.get(start)?;
    if start == caret {
        return None;
    }
    let query: String = chars[start + 1..caret].iter().collect();
    match first {
        '@' => Some(Token::Mention {
            range: start..end,
            query,
        }),
        '/' if start == 0 => Some(Token::Command {
            range: start..end,
            query,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_and_commands_are_found_at_the_caret() {
        assert_eq!(
            token_at("look at @src/ma", 15),
            Some(Token::Mention {
                range: 8..15,
                query: "src/ma".into()
            })
        );
        // The caret inside the word: the query is before it, the token runs to the word's end.
        assert_eq!(
            token_at("@main.rs please", 3),
            Some(Token::Mention {
                range: 0..8,
                query: "ma".into()
            })
        );
        assert_eq!(
            token_at("/comp", 5),
            Some(Token::Command {
                range: 0..5,
                query: "comp".into()
            })
        );
        // A slash in the middle of the message, an e-mail, a finished word: nothing.
        assert_eq!(token_at("see a/b", 7), None);
        assert_eq!(token_at("me@host", 7), None);
        assert_eq!(token_at("@file ", 6), None);
        assert_eq!(token_at("", 0), None);
    }
}
