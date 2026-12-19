//! The word being completed and the query at the cursor.

use flux_core::text::{CharClass, char_class};
use flux_core::{Rope, Selection};

/// Past this length the "word" is not one (a minified line): the session ends.
pub(in crate::editor::model::completion) const MAX_QUERY_CHARS: usize = 256;

// --- Words ---

pub(in crate::editor) fn is_word_char(c: char) -> bool {
    char_class(c) == CharClass::Word
}

/// Start of the word that ends at `pos`.
pub(in crate::editor) fn word_start(text: &Rope, pos: usize) -> usize {
    let mut start = pos;
    while start > 0 && pos - start < MAX_QUERY_CHARS && is_word_char(text.char(start - 1)) {
        start -= 1;
    }
    start
}

/// End of the word that starts at `pos`.
pub(in crate::editor::model::completion) fn word_end(text: &Rope, pos: usize) -> usize {
    let mut end = pos;
    while end < text.len_chars() && end - pos < MAX_QUERY_CHARS && is_word_char(text.char(end)) {
        end += 1;
    }
    end
}

/// The query of a session that starts at `word_start`: the word from there to the cursor, if the
/// cursor is still completing it.
pub(in crate::editor) fn query_at(
    text: &Rope,
    selection: &Selection,
    word_start: usize,
    before_start: Option<char>,
) -> Option<String> {
    let primary = selection.primary();
    let cursor = primary.head;
    if !primary.is_empty() || cursor < word_start || cursor - word_start > MAX_QUERY_CHARS {
        return None;
    }
    if word_start.checked_sub(1).map(|i| text.char(i)) != before_start {
        return None;
    }
    let query = text.slice(word_start..cursor).to_string();
    query.chars().all(is_word_char).then_some(query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::model::completion::starts_with_ignoring_case;

    #[test]
    fn words_and_queries() {
        let text = Rope::from_str("let foo_bar = x.ba\n");
        assert_eq!(word_start(&text, 11), 4);
        assert_eq!(word_start(&text, 18), 16);
        assert_eq!(word_end(&text, 5), 11);
        let at = |pos| Selection::point(pos);
        // Still in the word started at 16 ("ba" after the dot).
        assert_eq!(query_at(&text, &at(18), 16, Some('.')), Some("ba".into()));
        // Before the word start, past a non-word character, or the dot is gone: the session ends.
        assert_eq!(query_at(&text, &at(15), 16, Some('.')), None);
        assert_eq!(query_at(&text, &at(19), 16, Some('.')), None);
        assert_eq!(query_at(&text, &at(18), 16, Some(':')), None);
        assert_eq!(
            query_at(&text, &Selection::single(16, 18), 16, Some('.')),
            None
        );
        assert!(starts_with_ignoring_case("LineEnding", "lin"));
        assert!(!starts_with_ignoring_case("le", "len"));
    }
}
