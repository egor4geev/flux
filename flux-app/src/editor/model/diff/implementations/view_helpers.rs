//! Helpers of the viewer: notes, labels, words.

use std::ops::Range;

use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use gpui::Hsla;

use crate::editor::api::DiffSide;
use crate::i18n::{tr, trf};

/// The note in place of a side whose file isn't there: "The file doesn't exist in main".
pub(in crate::editor) fn missing_note(side: &DiffSide) -> String {
    match side {
        DiffSide::Revision { label, .. } => trf("The file doesn't exist in {0}", &[label]),
        DiffSide::WorkingCopy => tr("The file doesn't exist in the working tree").to_string(),
        DiffSide::Text { label, .. } => trf("{0}: the file didn't exist", &[label]),
    }
}

/// A side for the tab's title: its label, at most `max_chars` long.
/// `<stash>^1` against `<stash>` (or its untracked files, `<stash>^3`).
pub(in crate::editor) fn is_stash_pair(left: &DiffSide, right: &DiffSide) -> bool {
    let (DiffSide::Revision { rev: base, .. }, DiffSide::Revision { rev, .. }) = (left, right)
    else {
        return false;
    };
    let Some(stash) = base.strip_suffix("^1") else {
        return false;
    };
    rev == stash || rev.strip_suffix("^3") == Some(stash)
}

pub(in crate::editor) fn short_label(side: &DiffSide, max_chars: usize) -> String {
    let label = match side {
        DiffSide::Revision { label, .. } | DiffSide::Text { label, .. } => label.as_str(),
        DiffSide::WorkingCopy => tr("Working copy"),
    };
    if label.chars().count() <= max_chars {
        return label.to_string();
    }
    let mut short: String = label.chars().take(max_chars - 1).collect();
    short.push('…');
    short
}

/// Character ranges of a block's changed words in a document, the block starting at line `first`.
pub(in crate::editor) fn word_ranges(
    text: &Rope,
    first: u32,
    spans: &[(u32, Range<usize>)],
    color: Hsla,
) -> Vec<(Range<usize>, Hsla)> {
    let lines = text.len_lines();
    spans
        .iter()
        .filter_map(|(line, columns)| {
            let line = (first + line) as usize;
            if line >= lines {
                return None;
            }
            let start = line_start(text, line);
            let len = line_len(text, line);
            let range = start + columns.start.min(len)..start + columns.end.min(len);
            (!range.is_empty()).then_some((range, color))
        })
        .collect()
}

/// The first character of a line; past the last line, the end of the text.
pub(in crate::editor) fn char_of_line(text: &Rope, line: usize) -> usize {
    if line >= text.len_lines() {
        text.len_chars()
    } else {
        text.line_to_char(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_ranges_are_clamped_to_their_lines() {
        let text = Rope::from_str("one\r\ntwo three\n");
        let ranges = word_ranges(
            &text,
            1,
            &[(0, 4..9), (0, 8..20), (5, 0..1)],
            Hsla::default(),
        );
        let ranges: Vec<Range<usize>> = ranges.into_iter().map(|(range, _)| range).collect();
        // Line 1 starts at character 5 (after "one\r\n").
        assert_eq!(ranges, vec![9..14, 13..14]);
        assert_eq!(char_of_line(&text, 1), 5);
        assert_eq!(char_of_line(&text, 9), text.len_chars());
    }
}
