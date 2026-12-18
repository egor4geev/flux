use crate::plugins::ui::conversation::suggest::Token;

/// The word at `caret` (a character index) when it starts with one of `triggers`: "/" only at
/// the text's start, the others at any word's start.
pub(in crate::plugins::ui::conversation) fn token_at(
    text: &str,
    caret: usize,
    triggers: &[String],
) -> Option<Token> {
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
    let word: String = chars[start..caret].iter().collect();
    let trigger = triggers.iter().find(|trigger| {
        !trigger.is_empty() && word.starts_with(trigger.as_str()) && (*trigger != "/" || start == 0)
    })?;
    Some(Token {
        trigger: trigger.clone(),
        range: start..end,
        query: word[trigger.len()..].to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triggers() -> Vec<String> {
        vec!["@".into(), "/".into()]
    }

    #[test]
    fn a_trigger_asks_at_a_word_start_and_slash_only_at_the_start() {
        let token = token_at("Hi @ан", 6, &triggers()).unwrap();
        assert_eq!(token.trigger, "@");
        assert_eq!(token.range, 3..6);
        assert_eq!(token.query, "ан");
        // The query is what is before the caret; the word's end is replaced too.
        let token = token_at("@annabel", 3, &triggers()).unwrap();
        assert_eq!((token.query.as_str(), token.range), ("an", 0..8));
        assert_eq!(token_at("/st", 3, &triggers()).unwrap().query, "st");
        assert_eq!(token_at("@", 1, &triggers()).unwrap().query, "");
        // "/" in the middle, "@" inside a word, a space after it: nothing asks.
        assert_eq!(token_at("a /st", 5, &triggers()), None);
        assert_eq!(token_at("mail@host", 9, &triggers()), None);
        assert_eq!(token_at("@anna ", 6, &triggers()), None);
        assert_eq!(token_at("line\n@x", 7, &triggers()).unwrap().range, 5..7);
        assert_eq!(token_at("@anna", 5, &[]), None);
    }
}
