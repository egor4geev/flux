//! Keeping the sides level: a side with fewer lines of a block gets empty rows where the other one's
//! go on, so that everything after it is on the same row on both sides.

use std::cmp::Ordering;

use flux_git::Hunk;
use gpui::Background;

use crate::model::diff::Fold;
use crate::model::diff::implementations::folding::fold_gap;
use crate::wrap::Gap;

/// The gaps of the left side and of the right one: a row for each of `folds` (filled with `folded`),
/// the rows a block lacks on a side (filled with `missing`), and what makes the sides as long as each
/// other: at the end, and before a block while the diff is behind an edit.
pub fn level(
    hunks: &[Hunk],
    folds: &[Fold],
    old_lines: u32,
    new_lines: u32,
    missing: Option<Background>,
    folded: Option<Background>,
) -> (Vec<Gap>, Vec<Gap>) {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    // Empty rows on the side that has fewer lines, before `old` or `new`.
    let even =
        |left: &mut Vec<Gap>, right: &mut Vec<Gap>, old: (u32, u32), new: (u32, u32), fill| {
            let ((old_at, old_count), (new_at, new_count)) = (old, new);
            let rows = |line: u32, rows: u32| Gap {
                line: line as usize,
                hides: 0,
                rows: rows as usize,
                fill,
            };
            match old_count.cmp(&new_count) {
                Ordering::Less => left.push(rows(old_at, new_count - old_count)),
                Ordering::Greater => right.push(rows(new_at, old_count - new_count)),
                Ordering::Equal => {}
            }
        };
    let mut folds = folds.iter().peekable();
    let mut fold_until = |line: u32, left: &mut Vec<Gap>, right: &mut Vec<Gap>| {
        while let Some(fold) = folds.next_if(|fold| fold.old.start < line) {
            left.push(fold_gap(fold.old.start, fold.old.len(), folded));
            right.push(fold_gap(fold.new.start, fold.new.len(), folded));
        }
    };
    let (mut old, mut new) = (0, 0);
    for hunk in hunks {
        fold_until(hunk.old.start, &mut left, &mut right);
        even(
            &mut left,
            &mut right,
            (hunk.old.start, hunk.old.start.saturating_sub(old)),
            (hunk.new.start, hunk.new.start.saturating_sub(new)),
            None,
        );
        even(
            &mut left,
            &mut right,
            (hunk.old.end, hunk.old.len() as u32),
            (hunk.new.end, hunk.new.len() as u32),
            missing,
        );
        (old, new) = (hunk.old.end, hunk.new.end);
    }
    fold_until(u32::MAX, &mut left, &mut right);
    even(
        &mut left,
        &mut right,
        (old_lines, old_lines.saturating_sub(old)),
        (new_lines, new_lines.saturating_sub(new)),
        None,
    );
    (left, right)
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;
    use crate::model::diff::folds;
    use crate::wrap::WrapMap;
    use flux_core::Rope;

    fn hunk(old: Range<u32>, new: Range<u32>) -> Hunk {
        Hunk { old, new }
    }

    /// The rows each side takes, line by line, with the gaps.
    fn rows(lines: u32, gaps: Vec<Gap>) -> WrapMap {
        let mut map = WrapMap::default();
        let text = vec!["x"; lines as usize].join("\n");
        map.reset(&Rope::from_str(&text));
        map.set_gaps(gaps.into());
        map
    }

    #[test]
    fn the_sides_stay_level() {
        // One line more, two fewer, and a block of the same size.
        let hunks = [
            hunk(10..10, 10..11),
            hunk(30..34, 31..33),
            hunk(50..51, 49..50),
        ];
        let folds = folds(&hunks, 80, 79);
        let (left, right) = level(&hunks, &folds, 80, 79, None, None);
        let (old, new) = (rows(80, left), rows(79, right));
        assert_eq!(old.row_count(), new.row_count());
        for (before, after) in [(9, 9), (10, 11), (29, 30), (34, 33), (51, 50)] {
            assert_eq!(old.line_to_row(before), new.line_to_row(after), "{before}");
        }
        // A file that lost its last line break is as long as the other one.
        let (left, right) = level(&[], &[], 5, 6, None, None);
        assert_eq!((left.len(), right.len()), (1, 0));
    }

    #[test]
    fn a_block_starts_level_when_the_lines_before_it_do_not_match() {
        // Two lines typed above the second block, and the diff hasn't come yet.
        let hunks = [hunk(5..6, 5..6), hunk(20..21, 22..23)];
        let (left, right) = level(&hunks, &[], 30, 32, None, None);
        let (old, new) = (rows(30, left), rows(32, right));
        assert_eq!(old.line_to_row(20), new.line_to_row(22));
        assert_eq!(old.row_count(), new.row_count());
    }
}
