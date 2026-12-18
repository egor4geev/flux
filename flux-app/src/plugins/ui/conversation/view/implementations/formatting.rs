use crate::base::prompt_input;
use crate::plugins::model::conversation::markup;
use crate::plugins::ui::conversation::view::{FieldEdit, Mark};

/// `mark` on the characters `selected` of `text` as the field shows them (its marks hidden):
/// taken off when all of it has it already — a span reaching past the selection keeps the rest —
/// otherwise put on all of it, joining the spans of the mark it touches. The white space at the
/// selection's ends stays outside (`**word **` isn't bold to Markdown). With nothing selected: an
/// empty pair at the caret for what is typed next (the field drops it when the caret leaves), or
/// the caret's empty pair taken away. Monospace over several lines makes a block, ``` on lines of
/// their own; code holds no other marks. What was selected stays selected.
pub(crate) fn format_marks(text: &str, selected: std::ops::Range<usize>, mark: Mark) -> FieldEdit {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let parsed = markup::parse(text);
    let kind = mark.kind();
    let marks = mark.marks();
    let mut hidden = vec![false; n];
    for (_, span) in &parsed.spans {
        for at in span.open.clone().chain(span.close.clone()) {
            hidden[at] = true;
        }
    }
    let (from, to) = (selected.start.min(n), selected.end.min(n));
    // The shown characters selected, from the first not blank one to the last.
    let shown: Vec<usize> = (from..to)
        .filter(|&at| !hidden[at] && !chars[at].is_whitespace())
        .collect();
    let (Some(&start), Some(&last)) = (shown.first(), shown.last()) else {
        let blank = parsed
            .spans
            .iter()
            .find(|(of, span)| *of == kind && span.open.end == from && span.close.start == from);
        if let Some((_, span)) = blank {
            let at = span.open.start;
            return FieldEdit {
                range: at..span.close.end,
                text: String::new(),
                selected: at..at,
            };
        }
        // In a span of the mark, what is typed next goes without it: the caret steps out at the
        // span's ends; in the middle the span parts there (code isn't parted, the caret leaves).
        let around = parsed
            .spans
            .iter()
            .find(|(of, span)| *of == kind && span.open.end <= from && from <= span.close.start);
        if let Some((_, span)) = around {
            let caret = if from == span.open.end {
                Some(span.open.start)
            } else if from == span.close.start || kind == markup::Kind::Code {
                Some(span.close.end)
            } else {
                None
            };
            if let Some(caret) = caret {
                return FieldEdit {
                    range: from..from,
                    text: String::new(),
                    selected: caret..caret,
                };
            }
            let caret = from + marks.chars().count();
            return FieldEdit {
                range: from..from,
                text: format!("{marks}{marks}"),
                selected: caret..caret,
            };
        }
        let caret = from + marks.chars().count();
        return FieldEdit {
            range: from..from,
            text: format!("{marks}{marks}"),
            selected: caret..caret,
        };
    };
    let end = last + 1;
    let is_shown = |at: usize| !hidden[at] && !chars[at].is_whitespace();
    let touched: Vec<&prompt_input::Span> = parsed
        .spans
        .iter()
        .filter(|(of, span)| {
            *of == kind
                && shown
                    .iter()
                    .any(|&at| span.open.end <= at && at < span.close.start)
        })
        .map(|(_, span)| span)
        .collect();
    // The characters that go, and what comes in before the selection and after it.
    let mut cut = vec![false; n];
    let cut_marks = |cut: &mut Vec<bool>, marks: std::ops::Range<usize>| {
        marks.for_each(|at| cut[at] = true);
    };
    let mut before: Option<(usize, String)> = None;
    let mut after: Option<(usize, String)> = None;
    if shown.iter().all(|&at| kind.of(parsed.each[at])) {
        // Taken off. A span's text left before the selection keeps its opening mark and is
        // closed at the selection; the text after it, likewise.
        for span in &touched {
            if kind == markup::Kind::Code {
                cut_marks(&mut cut, span.open.clone());
                cut_marks(&mut cut, span.close.clone());
                // A block's own line breaks go with its fences.
                if span.open.len() >= 3 && chars.get(span.open.end) == Some(&'\n') {
                    cut[span.open.end] = true;
                }
                if span.close.len() >= 3 && chars[..span.close.start].last() == Some(&'\n') {
                    cut[span.close.start - 1] = true;
                }
                continue;
            }
            if (span.open.end..start).any(is_shown) {
                before = Some((start, marks.to_string()));
            } else {
                cut_marks(&mut cut, span.open.clone());
            }
            if (end..span.close.start).any(is_shown) {
                after = Some((end, marks.to_string()));
            } else {
                cut_marks(&mut cut, span.close.clone());
            }
        }
    } else {
        // Put on all of it: one span over the selection and the spans of the mark it touches.
        let a = touched
            .iter()
            .map(|span| span.open.start)
            .fold(start, usize::min);
        let b = touched
            .iter()
            .map(|span| span.close.end)
            .fold(end, usize::max);
        for (of, span) in &parsed.spans {
            // Code holds no other marks.
            let inner = kind == markup::Kind::Code && a <= span.open.start && span.close.end <= b;
            if inner || (*of == kind && touched.contains(&span)) {
                cut_marks(&mut cut, span.open.clone());
                cut_marks(&mut cut, span.close.clone());
            }
        }
        let (open, close) = if kind == markup::Kind::Code && chars[start..end].contains(&'\n') {
            let before = if a > 0 && chars[a - 1] != '\n' {
                "\n"
            } else {
                ""
            };
            let after = if b < n && chars[b] != '\n' { "\n" } else { "" };
            (format!("{before}```\n"), format!("\n```{after}"))
        } else {
            (marks.to_string(), marks.to_string())
        };
        before = Some((a, open));
        after = Some((b, close));
    }
    // The stretch that changes, its new text, and where the selection lands in it.
    let first_cut = cut.iter().position(|&gone| gone).unwrap_or(start);
    let last_cut = cut.iter().rposition(|&gone| gone).map_or(end, |at| at + 1);
    let lo = before
        .as_ref()
        .map_or(start, |(at, _)| *at)
        .min(first_cut)
        .min(start);
    let hi = after
        .as_ref()
        .map_or(end, |(at, _)| *at)
        .max(last_cut)
        .max(end);
    let mut out = String::new();
    let mut position = lo;
    let mut selected = start..end;
    for at in lo..=hi {
        if let Some((_, text)) = before.as_ref().filter(|(place, _)| *place == at) {
            out.push_str(text);
            position += text.chars().count();
        }
        if at == start {
            selected.start = position;
        }
        if at == end {
            selected.end = position;
        }
        if let Some((_, text)) = after.as_ref().filter(|(place, _)| *place == at) {
            out.push_str(text);
            position += text.chars().count();
        }
        if at < hi && !cut[at] {
            out.push(chars[at]);
            position += 1;
        }
    }
    FieldEdit {
        range: lo..hi,
        text: out,
        selected,
    }
}

/// The characters `selected` of `text` as a link to `address`: `[text](address)` — the address
/// itself as the text when nothing is selected; the caret after it.
pub(in crate::plugins::ui::conversation::view) fn link_marks(
    text: &str,
    selected: std::ops::Range<usize>,
    address: &str,
) -> FieldEdit {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (
        selected.start.min(chars.len()),
        selected.end.min(chars.len()),
    );
    let inner: String = chars[start..end].iter().collect();
    let label = if inner.trim().is_empty() {
        address
    } else {
        inner.as_str()
    };
    let link = format!("[{label}]({address})");
    let caret = start + link.chars().count();
    FieldEdit {
        range: start..end,
        text: link,
        selected: caret..caret,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_wraps_the_selection_in_markdown_marks() {
        let edit = |range, text: &str, selected| FieldEdit {
            range,
            text: text.to_string(),
            selected,
        };
        assert_eq!(
            format_marks("make it bold", 8..12, Mark::Bold),
            edit(8..12, "**bold**", 10..14)
        );
        // Again: the marks go.
        assert_eq!(
            format_marks("make it **bold**", 10..14, Mark::Bold),
            edit(8..16, "bold", 8..12)
        );
        // The field hides the marks: a bold word selected takes them with it.
        assert_eq!(
            format_marks("make it **bold**", 8..16, Mark::Bold),
            edit(8..16, "bold", 8..12)
        );
        // A part of a span: the rest keeps the mark.
        assert_eq!(
            format_marks("**abcd**", 3..5, Mark::Bold),
            edit(3..5, "**bc**", 5..7)
        );
        // Over a span and past it: one span.
        assert_eq!(
            format_marks("**ab**cd", 3..7, Mark::Bold),
            edit(0..7, "**abc**", 3..5)
        );
        // At the caret, and around the words only; the caret's empty pair goes again.
        assert_eq!(
            format_marks("ab", 1..1, Mark::Italic),
            edit(1..1, "____", 3..3)
        );
        assert_eq!(
            format_marks("x ****", 4..4, Mark::Bold),
            edit(2..6, "", 2..2)
        );
        // In a bold word with nothing selected: out of it at its end, parted in its middle.
        assert_eq!(
            format_marks("**ab**", 4..4, Mark::Bold),
            edit(4..4, "", 6..6)
        );
        assert_eq!(
            format_marks("**ab**", 3..3, Mark::Bold),
            edit(3..3, "****", 5..5)
        );
        // Code off: inline, and a block with its fences' line breaks.
        assert_eq!(
            format_marks("run `ls`", 4..8, Mark::Monospace),
            edit(4..8, "ls", 4..6)
        );
        assert_eq!(
            format_marks("```\na\n```", 0..9, Mark::Monospace),
            edit(0..9, "a", 0..1)
        );
        assert_eq!(
            format_marks("a word ", 2..7, Mark::Strikethrough),
            edit(2..6, "~~word~~", 4..8)
        );
        assert_eq!(
            format_marks("пароль 42", 7..9, Mark::Spoiler),
            edit(7..9, "||42||", 9..11)
        );
        assert_eq!(
            format_marks("run ls", 4..6, Mark::Monospace),
            edit(4..6, "`ls`", 5..7)
        );
        // Several lines of code: a block on lines of its own.
        assert_eq!(
            format_marks("x\nline1\nline2", 2..13, Mark::Monospace),
            edit(2..13, "```\nline1\nline2\n```", 6..17)
        );
        assert_eq!(
            format_marks("say a\nb now", 4..7, Mark::Monospace),
            edit(4..7, "\n```\na\nb\n```\n", 9..12)
        );
        assert_eq!(
            link_marks("see docs", 4..8, "https://x.y"),
            edit(4..8, "[docs](https://x.y)", 23..23)
        );
        assert_eq!(
            link_marks("go ", 3..3, "https://x.y"),
            edit(3..3, "[https://x.y](https://x.y)", 29..29)
        );
    }
}
