use flux_base::markdown::{fence_start, is_fence_end};

use crate::model::transcript::Segment;

/// The user's message as its bubble shows it: the fenced blocks of code, and between them the text
/// with its mentions; an `@` in the code is no mention. Backticks that nothing closes are text as
/// it was typed, and so is all that follows them.
pub(crate) fn message_segments(text: &str) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    // The fence of the open block, where the text before it ends and where its code begins.
    let mut open = None;
    let (mut start, mut at) = (0, 0);
    for line in text.split_inclusive('\n') {
        let next = at + line.len();
        match open {
            Some((fence, shown, code)) if is_fence_end(line, fence) => {
                segments.extend(split_mentions(&text[start..shown]));
                segments.push(Segment::Code(&text[code..at]));
                (open, start) = (None, next);
            }
            Some(_) => {}
            None => {
                if let Some((fence, info)) = fence_start(line) {
                    // More than a language after the backticks was written to be read.
                    let shown = if is_language(info) { at } else { next };
                    open = Some((fence, shown, next));
                }
            }
        }
        at = next;
    }
    let rest = &text[start..];
    if start == 0 || !rest.trim().is_empty() {
        segments.extend(split_mentions(rest));
    }
    // No empty line at the bottom of the bubble.
    if let Some(Segment::Code(code)) = segments.last_mut() {
        *code = code.trim_end_matches(['\n', '\r']);
    }
    segments.retain(|segment| *segment != Segment::Code(""));
    if segments.is_empty() && !text.is_empty() {
        // Nothing but a fence: as it was typed.
        segments.push(Segment::Text(text));
    }
    segments
}

/// `rust`, `c++`, `rust,ignore`.
fn is_language(info: &str) -> bool {
    info.chars()
        .all(|c| c.is_ascii_alphanumeric() || "+#-_.,".contains(c))
}

/// The text of [`message_segments`]: what ⌘F looks through is what the bubble shows.
pub(crate) fn bubble_shown(text: &str) -> String {
    message_segments(text)
        .into_iter()
        .map(|segment| match segment {
            Segment::Text(text) | Segment::Code(text) => text,
            Segment::Mention { raw, .. } => raw,
        })
        .collect()
}

/// Splits the text at file mentions: `@` at the start or after whitespace, then the path up to
/// whitespace, with an optional `#L3` or `#L3-9`; punctuation that ends a sentence stays text.
pub(crate) fn split_mentions(text: &str) -> Vec<Segment<'_>> {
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

    #[test]
    fn blocks_of_code_lose_their_fences() {
        let mention = Segment::Mention {
            raw: "@a.rs",
            path: "a.rs",
            lines: None,
        };
        assert_eq!(
            message_segments("see @a.rs\n\n```rust\n@derive\nlet a = 1;\n```\nand this\n"),
            [
                Segment::Text("see "),
                mention.clone(),
                Segment::Text("\n\n"),
                Segment::Code("@derive\nlet a = 1;\n"),
                Segment::Text("and this\n"),
            ]
        );
        // The last block has no empty line under it.
        let last = [Segment::Text("so:\n"), Segment::Code("a\n\n  b")];
        assert_eq!(message_segments("so:\n```\na\n\n  b\n```\n"), last);
        // Nothing closes the second one: the message goes on as text.
        assert_eq!(
            message_segments("```\na\n```\nso ``` is\n```\nand @a.rs"),
            [
                Segment::Code("a\n"),
                Segment::Text("so ``` is\n```\nand "),
                mention.clone()
            ]
        );
        // Shorter backticks inside don't close it; a block at the start keeps the mention after it.
        assert_eq!(
            message_segments("````\n```\n````\n@a.rs"),
            [Segment::Code("```\n"), mention]
        );
        assert_eq!(message_segments("```\n```"), [Segment::Text("```\n```")]);
        assert_eq!(
            message_segments("``` error: foo\nbar\n```"),
            [Segment::Text("``` error: foo\n"), Segment::Code("bar")]
        );
        assert_eq!(
            message_segments("```ошибка\nbar\n```"),
            [Segment::Text("```ошибка\n"), Segment::Code("bar")]
        );
        assert_eq!(message_segments("no `code`"), [Segment::Text("no `code`")]);
        assert!(message_segments("").is_empty());
    }

    #[test]
    fn the_shown_text_is_the_message_without_the_fences() {
        let text = "From tests · a\n\n```\ntest: a\ncmd:  cargo test\n```";
        assert_eq!(
            bubble_shown(text),
            "From tests · a\n\ntest: a\ncmd:  cargo test"
        );
        assert_eq!(bubble_shown("fix @a.rs, please"), "fix @a.rs, please");
    }
}
