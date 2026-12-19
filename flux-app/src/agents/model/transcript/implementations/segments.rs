use crate::agents::model::transcript::Segment;

/// Splits the text at file mentions: `@` at the start or after whitespace, then the path up to
/// whitespace, with an optional `#L3` or `#L3-9`; punctuation that ends a sentence stays text.
pub(in crate::agents) fn split_mentions(text: &str) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    let mut plain_start = 0;
    let mut index = 0;
    let bytes = text.as_bytes();
    while index < text.len() {
        let at_word_start = index == 0 || bytes[index - 1].is_ascii_whitespace();
        if bytes[index] == b'@' && at_word_start {
            let end = text[index..]
                .find(char::is_whitespace)
                .map_or(text.len(), |offset| index + offset);
            let raw =
                text[index..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'']);
            let (path, lines) = match raw[1..].split_once("#L") {
                Some((path, range)) => {
                    let mut numbers = range.splitn(2, '-').map(|n| n.parse::<usize>().ok());
                    match (numbers.next().flatten(), numbers.next()) {
                        (Some(first), None) => (path, Some((first, first))),
                        (Some(first), Some(Some(last))) => (path, Some((first, last.max(first)))),
                        _ => (&raw[1..], None),
                    }
                }
                None => (&raw[1..], None),
            };
            if !path.is_empty() {
                if plain_start < index {
                    segments.push(Segment::Text(&text[plain_start..index]));
                }
                let raw = &text[index..index + raw.len()];
                segments.push(Segment::Mention { raw, path, lines });
                index += raw.len();
                plain_start = index;
                continue;
            }
        }
        index += text[index..].chars().next().map_or(1, char::len_utf8);
    }
    if plain_start < text.len() {
        segments.push(Segment::Text(&text[plain_start..]));
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_split_out_of_the_text() {
        let segments = split_mentions("fix @src/a.rs#L3-9, and @b.rs please; mail me@x.com");
        assert_eq!(
            segments,
            [
                Segment::Text("fix "),
                Segment::Mention {
                    raw: "@src/a.rs#L3-9",
                    path: "src/a.rs",
                    lines: Some((3, 9))
                },
                Segment::Text(", and "),
                Segment::Mention {
                    raw: "@b.rs",
                    path: "b.rs",
                    lines: None
                },
                Segment::Text(" please; mail me@x.com"),
            ]
        );
        assert_eq!(
            split_mentions("@one#L7"),
            [Segment::Mention {
                raw: "@one#L7",
                path: "one",
                lines: Some((7, 7))
            }]
        );
        assert_eq!(split_mentions("just @"), [Segment::Text("just @")]);
    }
}
