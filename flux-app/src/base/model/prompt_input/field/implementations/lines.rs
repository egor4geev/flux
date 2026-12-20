//! Logical lines and character offsets before shaping.

use flux_core::Rope;

use crate::base::model::prompt_input::field::{Look, Stretches};

/// A stretch of the text (characters or drawn columns) and how it looks.
type Stretch = (std::ops::Range<usize>, Look);

/// A logical line's text as drawn: tabs as spaces (one character for one, so the positions
/// stay), no line break.
fn display_text(line: &str) -> String {
    line.trim_end_matches(['\n', '\r']).replace('\t', " ")
}

/// Character → byte offsets of `text`, one more than characters.
pub(in crate::base) fn char_to_byte(text: &str) -> Vec<usize> {
    let mut offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    offsets.push(text.len());
    offsets
}

/// A logical line as drawn: the styling's line (its marks left out), or the plain text's.
pub(in crate::base) fn drawn<'a>(
    text: &Rope,
    index: usize,
    styled: Option<&'a Stretches>,
    plain: &'a mut String,
) -> (&'a str, &'a [usize], &'a [Stretch]) {
    match styled.and_then(|styled| styled.lines.get(index)) {
        Some(line) => (&line.display, &line.columns, &line.looks),
        None => {
            *plain = display_text(&text.line(index).to_string());
            (plain.as_str(), &[], &[])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::prompt_input::field::{is_only_breaks, normalize};

    #[test]
    fn text_is_drawn_without_breaks_and_tabs_keep_positions() {
        assert_eq!(display_text("a\tb\n"), "a b");
        assert_eq!(display_text("x\r\n"), "x");
        assert_eq!(char_to_byte("aж"), vec![0, 1, 3]);
        assert_eq!(normalize("a\r\nb\rc"), "a\nb\nc");
        assert!(is_only_breaks("\n") && is_only_breaks("\t") && !is_only_breaks("a\n"));
    }
}
