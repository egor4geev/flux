use flux_core::Rope;

use crate::base::api::Markup;
use crate::base::ui::prompt_input::conceal::Concealed;
use crate::base::ui::prompt_input::field::{DrawnLine, Stretches};

impl Stretches {
    /// The lines of `text` with `markup`: its marks left out, its looks cut at the line breaks.
    pub(in crate::base::ui::prompt_input::field) fn new(text: &Rope, markup: Markup) -> Self {
        let concealed = Concealed::new(text, markup.spans);
        let looks = markup.looks;
        let mut lines = Vec::with_capacity(text.len_lines());
        let mut next = 0;
        for index in 0..text.len_lines() {
            let start = text.line_to_char(index);
            let line = text.line(index);
            let len = display_len(&line);
            let end = start + len;
            let mut display = String::with_capacity(line.len_bytes());
            let mut columns = Vec::with_capacity(len + 1);
            let mut shown = 0;
            for (offset, c) in line.chars().take(len).enumerate() {
                columns.push(shown);
                if concealed.hides() && concealed.is_hidden(start + offset) {
                    continue;
                }
                display.push(if c == '\t' { ' ' } else { c });
                shown += 1;
            }
            columns.push(shown);
            if shown == len {
                columns.clear();
            }
            while looks.get(next).is_some_and(|(range, _)| range.end <= start) {
                next += 1;
            }
            let column = |pos: usize| {
                if columns.is_empty() {
                    pos
                } else {
                    columns[pos]
                }
            };
            let line_looks = looks[next..]
                .iter()
                .take_while(|(range, _)| range.start < end)
                .filter_map(|(range, look)| {
                    let from = column(range.start.max(start) - start);
                    let to = column(range.end.min(end) - start);
                    (from < to).then_some((from..to, *look))
                })
                .collect();
            lines.push(DrawnLine {
                display,
                columns,
                looks: line_looks,
            });
        }
        Stretches {
            text: text.to_string(),
            lines,
            concealed,
        }
    }
}

/// The number of characters a logical line draws (without its line break).
fn display_len(line: &flux_core::RopeSlice) -> usize {
    let mut len = line.len_chars();
    while len > 0 && matches!(line.char(len - 1), '\n' | '\r') {
        len -= 1;
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::ui::prompt_input::conceal::Span;
    use crate::base::ui::prompt_input::field::Look;

    #[test]
    fn styled_lines_leave_the_marks_out() {
        let bold = Look {
            bold: true,
            ..Look::default()
        };
        // The bold span's marks hidden, its looks cut at the line break, in drawn columns.
        let text = Rope::from_str("**one\ntwo** x\n");
        let markup = Markup {
            looks: vec![(2..9, bold)],
            spans: vec![Span {
                open: 0..2,
                close: 9..11,
            }],
        };
        let line = |display: &str, columns: Vec<usize>, looks| DrawnLine {
            display: display.to_string(),
            columns,
            looks,
        };
        assert_eq!(
            Stretches::new(&text, markup).lines,
            vec![
                line("one", vec![0, 0, 0, 1, 2, 3], vec![(0..3, bold)]),
                line("two x", vec![0, 1, 2, 3, 3, 3, 4, 5], vec![(0..3, bold)]),
                line("", vec![], vec![]),
            ]
        );
    }
}
