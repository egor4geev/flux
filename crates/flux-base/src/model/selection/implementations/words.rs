//! Word and paragraph boundaries in a message.

use std::ops::Range;

use flux_agent::EntryId;

use crate::model::selection::{Drawn, Point};

/// The word around `point` (letters, digits, `_`), or the character there.
pub fn word_at(drawn: &Drawn, entry: EntryId, point: Point) -> (Point, Point) {
    let drawn = drawn.borrow();
    let Some(text) = drawn
        .get(&entry)
        .and_then(|texts| texts.texts.get(point.text))
    else {
        return (point, point);
    };
    let range = word_range(&text.text, point.byte);
    (
        Point {
            text: point.text,
            byte: range.start,
        },
        Point {
            text: point.text,
            byte: range.end,
        },
    )
}

/// The whole text `point` is in (a triple click), clipped to the visible fold when collapsed.
pub fn text_at(drawn: &Drawn, entry: EntryId, point: Point) -> (Point, Point) {
    let drawn = drawn.borrow();
    let end = drawn
        .get(&entry)
        .and_then(|texts| {
            let text = texts.texts.get(point.text)?;
            if let Some(limit) = texts.clip_bottom
                && let Some(layout) = text.layout.as_ref()
                && layout.bounds().bottom() > limit + gpui::px(0.5)
            {
                let bounds = layout.bounds();
                let y = (limit - gpui::px(1.)).max(bounds.top());
                let byte = match layout.index_for_position(gpui::Point::new(bounds.right(), y)) {
                    Ok(byte) | Err(byte) => byte.min(text.text.len()),
                };
                return Some(byte);
            }
            Some(text.text.len())
        })
        .unwrap_or(point.byte);
    (
        Point {
            text: point.text,
            byte: 0,
        },
        Point {
            text: point.text,
            byte: end,
        },
    )
}

/// The byte range of the word at `byte` of `text`; on a space or a sign — that character.
pub fn word_range(text: &str, byte: usize) -> Range<usize> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let byte = byte.min(text.len());
    let at = text[byte..].chars().next();
    let before = text[..byte].chars().next_back();
    let word = match (at, before) {
        (Some(c), _) if is_word(c) => true,
        (_, Some(c)) if is_word(c) => true,
        _ => false,
    };
    if !word {
        return match at {
            Some(c) => byte..byte + c.len_utf8(),
            None => byte..byte,
        };
    }
    let start = text[..byte]
        .char_indices()
        .rev()
        .take_while(|&(_, c)| is_word(c))
        .last()
        .map_or(byte, |(index, _)| index);
    let end = text[byte..]
        .char_indices()
        .find(|&(_, c)| !is_word(c))
        .map_or(text.len(), |(index, _)| byte + index);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_letters_digits_and_underscores() {
        let text = "let foo_bar = 42; привет!";
        assert_eq!(&text[word_range(text, 5)], "foo_bar");
        assert_eq!(&text[word_range(text, 4)], "foo_bar");
        assert_eq!(&text[word_range(text, 11)], "foo_bar");
        assert_eq!(&text[word_range(text, 12)], "=");
        assert_eq!(&text[word_range(text, 14)], "42");
        let cyrillic = text.find('п').unwrap() + 2;
        assert_eq!(&text[word_range(text, cyrillic)], "привет");
        assert_eq!(word_range(text, text.len()), text.len()..text.len());
    }
}
