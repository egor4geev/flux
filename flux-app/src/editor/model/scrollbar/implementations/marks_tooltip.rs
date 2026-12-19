//! What the marks' tooltip says of a Git change.

use std::ops::Range;

use flux_git::HunkKind;

use crate::i18n::{tr, trf};

/// "Added lines 3–5", "Lines deleted after line 7" — the lines from 1.
pub(in crate::editor) fn change_text(kind: HunkKind, lines: &Range<usize>) -> String {
    let first = lines.start + 1;
    let last = lines.end;
    match kind {
        HunkKind::Deleted if lines.start == 0 => tr("Lines deleted at the start").into(),
        HunkKind::Deleted => trf("Lines deleted after line {0}", &[&lines.start]),
        HunkKind::Added if last <= first => trf("Added line {0}", &[&first]),
        HunkKind::Added => trf("Added lines {0}–{1}", &[&first, &last]),
        HunkKind::Modified if last <= first => trf("Modified line {0}", &[&first]),
        HunkKind::Modified => trf("Modified lines {0}–{1}", &[&first, &last]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_texts_count_lines_from_one() {
        assert_eq!(change_text(HunkKind::Added, &(2..3)), "Added line 3");
        assert_eq!(
            change_text(HunkKind::Modified, &(2..5)),
            "Modified lines 3–5"
        );
        assert_eq!(
            change_text(HunkKind::Deleted, &(7..7)),
            "Lines deleted after line 7"
        );
        assert_eq!(
            change_text(HunkKind::Deleted, &(0..0)),
            "Lines deleted at the start"
        );
    }
}
