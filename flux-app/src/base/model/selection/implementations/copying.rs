//! Joining selected text across blocks, lines and cells.

use crate::base::api::Joint;
use crate::base::model::selection::{Drawn, Part, Selection, range_in};

/// The selected text of the message, as it would be copied: texts joined by their joints, list
/// items with their markers when taken from their start.
pub(in crate::base) fn selected_text(drawn: &Drawn, selection: &Selection) -> Option<String> {
    if selection.is_empty() {
        return None;
    }
    let drawn = drawn.borrow();
    let texts = drawn.get(&selection.entry)?;
    let (start, end) = selection.range();
    let parts: Vec<Part> = texts
        .texts
        .iter()
        .enumerate()
        .map(|(index, text)| Part {
            text: &text.text,
            joint: text.joint,
            marker: text.marker.as_ref().map(|marker| marker.as_ref()),
            range: range_in(start, end, index, text.text.len()),
        })
        .collect();
    let copied = join(&parts, start.text != end.text);
    (!copied.is_empty()).then_some(copied)
}

/// The selected stretches of `parts` joined; `several` — the selection spans texts, so list
/// items taken whole keep their markers.
fn join(parts: &[Part], several: bool) -> String {
    let mut out = String::new();
    let mut first = true;
    for part in parts {
        let Some(range) = part.range.clone() else {
            continue;
        };
        if !first {
            out.push_str(match part.joint {
                Joint::Block => "\n\n",
                Joint::Line => "\n",
                Joint::Cell => "\t",
            });
        }
        first = false;
        if let Some(marker) = part.marker.filter(|_| several && range.start == 0) {
            out.push_str(marker);
            out.push(' ');
        }
        out.push_str(&part.text[range]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_join_blocks_lines_and_cells() {
        let part = |text, joint, marker, range| Part {
            text,
            joint,
            marker,
            range,
        };
        let parts = [
            part("Intro text", Joint::Block, None, Some(6..10)),
            part("first", Joint::Block, Some("•"), Some(0..5)),
            part("second", Joint::Line, Some("•"), Some(0..6)),
            part("a", Joint::Block, None, Some(0..1)),
            part("b", Joint::Cell, None, Some(0..1)),
            part("c", Joint::Line, None, Some(0..1)),
            part("tail", Joint::Block, None, None),
        ];
        assert_eq!(join(&parts, true), "text\n\n• first\n• second\n\na\tb\nc");
        // Within one item: no marker.
        let one = [part("second", Joint::Line, Some("•"), Some(0..3))];
        assert_eq!(join(&one, false), "sec");
    }

    #[test]
    fn backwards_copy_keeps_the_selected_message_without_layouts() {
        use crate::base::model::selection::{Point, Text, Texts, prune, text_at, word_at};

        let drawn = Drawn::default();
        let message = || Texts {
            frame: 1,
            texts: vec![Text {
                text: "a мир".into(),
                joint: Joint::Block,
                marker: None,
                layout: None,
            }],
        };
        drawn.borrow_mut().insert(1, message());
        drawn.borrow_mut().insert(2, message());
        let point = Point { text: 0, byte: 4 };
        let (head, anchor) = word_at(&drawn, 1, point);
        let selection = Selection {
            entry: 1,
            anchor,
            head,
            dragging: false,
        };
        prune(&drawn, 3, Some(&selection));
        assert!(!drawn.borrow().contains_key(&2));
        assert_eq!(text_at(&drawn, 1, point).0.byte, 0);
        assert_eq!(selected_text(&drawn, &selection).as_deref(), Some("мир"));
    }
}
