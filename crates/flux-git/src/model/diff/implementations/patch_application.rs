use std::ops::Range;

use crate::model::diff::{Hunk, line_ranges};

/// The base text with only some hunks applied: the content of a partial commit (the checked
/// changes of a file), or of a partial rollback (the base with the kept changes). `hunks` must come
/// from `diff_lines(old, new)`.
pub fn apply_hunks(old: &str, new: &str, hunks: &[Hunk], apply: impl Fn(&Hunk) -> bool) -> String {
    let old_lines = line_ranges(old);
    let new_lines = line_ranges(new);
    let lines = |text: &str, ranges: &[Range<usize>], span: &Range<u32>| -> String {
        let span = span.start as usize..(span.end as usize).min(ranges.len());
        match (
            ranges.get(span.start),
            span.end.checked_sub(1).and_then(|i| ranges.get(i)),
        ) {
            (Some(first), Some(last)) if !span.is_empty() => {
                text[first.start..last.end].to_string()
            }
            _ => String::new(),
        }
    };
    let mut result = String::with_capacity(old.len().max(new.len()));
    let mut at = 0u32;
    for hunk in hunks {
        result.push_str(&lines(old, &old_lines, &(at..hunk.old.start)));
        if apply(hunk) {
            result.push_str(&lines(new, &new_lines, &hunk.new));
        } else {
            result.push_str(&lines(old, &old_lines, &hunk.old));
        }
        at = hunk.old.end;
    }
    result.push_str(&lines(old, &old_lines, &(at..old_lines.len() as u32)));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::diff::diff_lines;

    #[test]
    fn some_hunks_are_applied() {
        let old = "a\nb\nc\nd\ne\n";
        let new = "a\nB\nc\nx\ny\nd\n";
        let hunks = diff_lines(old, new);
        assert_eq!(apply_hunks(old, new, &hunks, |_| true), new);
        assert_eq!(apply_hunks(old, new, &hunks, |_| false), old);
        // Only the first change (b → B) is committed: the rest stays as in the base.
        let first = hunks[0].clone();
        assert_eq!(
            apply_hunks(old, new, &hunks, |h| *h == first),
            "a\nB\nc\nd\ne\n"
        );
        // Everything but the deletion of "e".
        let deletion = hunks[2].clone();
        assert_eq!(
            apply_hunks(old, new, &hunks, |h| *h != deletion),
            "a\nB\nc\nx\ny\nd\ne\n"
        );
    }

    #[test]
    fn apply_works_without_final_newlines() {
        let old = "a\nb";
        let new = "a\nc";
        let hunks = diff_lines(old, new);
        assert_eq!(apply_hunks(old, new, &hunks, |_| true), new);
        assert_eq!(apply_hunks(old, new, &hunks, |_| false), old);
    }
}
