use crate::model::transcript::{Mention, Segment, split_mentions};

/// The mentions at the start and the end of a message, and the text between them: ⌥⌘K and "Fix
/// with Claude" put the file and the lines first; mentions inside a sentence stay in it.
pub(crate) fn edge_mentions(text: &str) -> (Vec<Mention<'_>>, &str) {
    let segments = split_mentions(text);
    let is_space =
        |segment: &Segment| matches!(segment, Segment::Text(text) if text.trim().is_empty());
    let mut start = 0;
    let mut chips = Vec::new();
    while start < segments.len() {
        if let Some(chip) = mention(&segments[start]) {
            chips.push(chip);
        } else if !is_space(&segments[start]) {
            break;
        }
        start += 1;
    }
    let mut end = segments.len();
    let mut tail = Vec::new();
    while end > start {
        if let Some(chip) = mention(&segments[end - 1]) {
            tail.push(chip);
        } else if !is_space(&segments[end - 1]) {
            break;
        }
        end -= 1;
    }
    tail.reverse();
    chips.extend(tail);
    // The text between the first and the last segment kept, as it is in the message.
    let rest = match (
        segments.get(start),
        end.checked_sub(1).and_then(|last| segments.get(last)),
    ) {
        (Some(first), Some(last)) if start < end => {
            let from = segment_offset(text, first);
            let to = segment_offset(text, last) + segment_text(last).len();
            &text[from..to]
        }
        _ => "",
    };
    (chips, rest.trim())
}

/// A segment as a chip, when it is a mention.
fn mention<'a>(segment: &Segment<'a>) -> Option<Mention<'a>> {
    match *segment {
        Segment::Mention { raw, path, lines } => Some(Mention { raw, path, lines }),
        Segment::Text(_) | Segment::Code(_) => None,
    }
}

fn segment_text<'a>(segment: &Segment<'a>) -> &'a str {
    match *segment {
        Segment::Text(text) | Segment::Code(text) => text,
        Segment::Mention { raw, .. } => raw,
    }
}

/// Where a segment (a slice of `text`) starts in it.
fn segment_offset(text: &str, segment: &Segment) -> usize {
    segment_text(segment).as_ptr() as usize - text.as_ptr() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_at_the_ends_become_chips() {
        let (chips, text) = edge_mentions("@src/a.rs#L3-9 why does @b.rs fail? @c.rs");
        let paths: Vec<&str> = chips.iter().map(|chip| chip.path).collect();
        assert_eq!(paths, ["src/a.rs", "c.rs"]);
        assert_eq!(chips[0].lines, Some((3, 9)));
        assert_eq!(text, "why does @b.rs fail?");
        let (chips, text) = edge_mentions("@only.rs");
        assert_eq!(chips.len(), 1);
        assert_eq!(text, "");
        let (chips, text) = edge_mentions("plain text");
        assert!(chips.is_empty());
        assert_eq!(text, "plain text");
    }
}
