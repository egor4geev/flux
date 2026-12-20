//! Text to send and the range deleted back to the start of the line.

use flux_core::{Range, Rope};

use crate::base::api::Markup;
use crate::base::model::prompt_input::field::Stretches;

/// The parent's styling: the markup of the text.
pub type Styling = fn(&str) -> Markup;

/// Removes empty formatting pairs when the field prepares a message on the UI thread.
pub(in crate::base) fn text_to_send(text: &Rope, styled: &Stretches) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (start, end, _) in styled.concealed.blank_spans(usize::MAX) {
        out.push_str(&text.slice(last..start).to_string());
        last = end;
    }
    out.push_str(&text.slice(last..).to_string());
    out
}

/// Finds the range for Delete to Line Start on the UI thread, before editing the document.
pub(in crate::base) fn line_start_range(text: &Rope, range: Range) -> (usize, usize) {
    let from = if range.is_empty() {
        text.line_to_char(text.char_to_line(range.head))
    } else {
        range.from()
    };
    let from = if from == range.to() && from > 0 {
        // At the start of a line: the line break before it.
        from - 1
    } else {
        from
    };
    let to = range.to();
    (from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::prompt_input::conceal::Span;

    #[test]
    fn sending_omits_empty_pairs_inside_text() {
        let text = Rope::from_str("a****b");
        let styled = Stretches::new(
            &text,
            Markup {
                looks: vec![],
                spans: vec![Span {
                    open: 1..3,
                    close: 3..5,
                }],
            },
        );
        assert_eq!(text_to_send(&text, &styled), "ab");
    }

    #[test]
    fn deletion_at_line_start_takes_the_previous_break() {
        let text = Rope::from_str("ю\nabc");
        assert_eq!(line_start_range(&text, Range::point(2)), (1, 2));
        assert_eq!(line_start_range(&text, Range::point(4)), (2, 4));
        assert_eq!(line_start_range(&text, Range::point(0)), (0, 0));
    }
}
