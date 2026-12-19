use flux_plugin::api::ui::{Message, MessagePart};

use crate::base::selection;

/// A message's key in the selection's store ([`selection`] numbers its messages).
pub(in crate::plugins) fn select_key(id: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::hash::DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish()
}

/// The texts a message draws selectable, in drawing order: those of its `text`, `quote` and `code`
/// parts (a part's spans joined, a code block's text as it came).
pub(in crate::plugins) fn selectable_texts(message: &Message) -> Vec<String> {
    message
        .parts
        .iter()
        .filter_map(|part| match part {
            MessagePart::Text(spans) | MessagePart::Quote(spans) => {
                Some(spans.iter().map(|span| span.text.as_str()).collect())
            }
            MessagePart::Code(code) => Some(code.text.clone()),
            _ => None,
        })
        .collect()
}

/// The message's text — `texts` (in drawing order) without the empty ones, a line break between
/// two — and the bytes of it a selection from `start` to `end` (points in `texts`) covers.
pub(in crate::plugins) fn stretch(
    texts: &[String],
    start: selection::Point,
    end: selection::Point,
) -> (String, std::ops::Range<usize>) {
    let mut joined = String::new();
    // Where each text starts in the joined text (an empty one: where the next one would).
    let mut starts = Vec::with_capacity(texts.len());
    for text in texts {
        if !text.is_empty() && !joined.is_empty() {
            joined.push('\n');
        }
        starts.push(joined.len());
        joined.push_str(text);
    }
    let place = |point: selection::Point| match texts.get(point.text) {
        Some(text) => {
            let mut byte = starts[point.text] + point.byte.min(text.len());
            while !joined.is_char_boundary(byte) {
                byte -= 1;
            }
            byte
        }
        None => joined.len(),
    };
    let (from, to) = (place(start), place(end));
    let range = from.min(to)..to.max(from);
    (joined, range)
}

/// The selected `range` of a message's `text` as a quote (API 0.5): without the white space around
/// it, and where it starts in UTF-16 code units; none when nothing but white space is selected.
pub(in crate::plugins) fn quote(
    text: &str,
    range: std::ops::Range<usize>,
) -> Option<(String, u32)> {
    let selected = &text[range.clone()];
    let trimmed = selected.trim();
    if trimmed.is_empty() {
        return None;
    }
    let start = range.start + (selected.len() - selected.trim_start().len());
    let offset = text[..start].encode_utf16().count() as u32;
    Some((trimmed.to_string(), offset))
}

#[cfg(test)]
mod tests {
    use super::super::fixtures;
    use super::*;

    fn point(text: usize, byte: usize) -> selection::Point {
        selection::Point { text, byte }
    }

    #[test]
    fn a_selection_is_a_stretch_of_the_texts_joined_by_line_breaks() {
        let texts = [
            "Hello world".to_string(),
            String::new(),
            "fn main() {}".into(),
        ];
        let (text, range) = stretch(&texts, point(0, 6), point(2, 2));
        assert_eq!(text, "Hello world\nfn main() {}");
        assert_eq!(&text[range.clone()], "world\nfn");
        assert_eq!(quote(&text, range), Some(("world\nfn".to_string(), 6)));
        // Backwards, and ending in the empty text: up to the end of the one before it.
        let (text, range) = stretch(&texts, point(1, 0), point(0, 6));
        assert_eq!(&text[range], "world");
        // White space around a quote stays out; the place counts UTF-16 code units.
        let texts = ["Привет, 🌍 мир ".to_string()];
        let start = texts[0].find('🌍').unwrap() - 1;
        let (text, range) = stretch(&texts, point(0, start), point(0, texts[0].len()));
        assert_eq!(quote(&text, range), Some(("🌍 мир".to_string(), 8)));
        let (text, range) = stretch(&texts, point(0, 13), point(0, 14));
        assert_eq!(quote(&text, range), None);
        // A place inside a character goes back to its start.
        let (text, range) = stretch(&texts, point(0, 7), point(0, 8));
        assert_eq!(&text[range], "в");
    }

    #[test]
    fn selection_keys_and_texts_follow_the_message() {
        let message = fixtures::message("a", 1, 0);
        assert_eq!(select_key(&message.id), select_key("a"));
        assert_eq!(selectable_texts(&message), ["one", "two"]);
    }
}
