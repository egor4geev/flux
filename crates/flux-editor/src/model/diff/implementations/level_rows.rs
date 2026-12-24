//! Keeping the sides level: what didn't change is folded, and a side with fewer lines of a block
//! gets empty rows where the other one's go on.

use std::cmp::Ordering;

use flux_git::Hunk;
use gpui::Background;

use crate::model::diff::Fold;
use crate::wrap::Gap;

/// The lines that stay in sight around a block.
const AROUND: u32 = 3;

/// Fewer lines than this aren't worth a fold.
const LEAST: u32 = 4;

/// What didn't change between the blocks and is long enough to fold; `old_lines` and `new_lines` —
/// how many lines the sides have. Nothing changed at all — nothing to fold around.
pub fn folds(hunks: &[Hunk], old_lines: u32, new_lines: u32) -> Vec<Fold> {
    if hunks.is_empty() {
        return Vec::new();
    }
    let mut folds = Vec::new();
    let (mut old, mut new) = (0, 0);
    for index in 0..=hunks.len() {
        let next = hunks.get(index);
        let (old_end, new_end) = next.map_or((old_lines, new_lines), |hunk| {
            (hunk.old.start, hunk.new.start)
        });
        let same = old_end.saturating_sub(old).min(new_end.saturating_sub(new));
        let above = if index == 0 { 0 } else { AROUND };
        let below = if next.is_none() { 0 } else { AROUND };
        if same >= above + LEAST + below {
            let hidden = same - above - below;
            folds.push(Fold {
                old: old + above..old + above + hidden,
                new: new + above..new + above + hidden,
            });
        }
        if let Some(hunk) = next {
            (old, new) = (hunk.old.end, hunk.new.end);
        }
    }
    folds
}

fn fold_gap(line: u32, hides: usize) -> Gap {
    Gap {
        line: line as usize,
        hides,
        rows: 1,
        fill: None,
    }
}

/// The gaps of the left side and of the right one: a row for each of `folds`, the rows a block lacks
/// on a side (filled with `missing`), and what makes the sides as long as each other.
pub fn level(
    hunks: &[Hunk],
    folds: &[Fold],
    old_lines: u32,
    new_lines: u32,
    missing: Option<Background>,
) -> (Vec<Gap>, Vec<Gap>) {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let empty = |line: u32, rows: u32, fill| Gap {
        line: line as usize,
        hides: 0,
        rows: rows as usize,
        fill,
    };
    let mut folds = folds.iter().peekable();
    let mut fold_until = |line: u32, left: &mut Vec<Gap>, right: &mut Vec<Gap>| {
        while let Some(fold) = folds.next_if(|fold| fold.old.start < line) {
            left.push(fold_gap(fold.old.start, fold.old.len()));
            right.push(fold_gap(fold.new.start, fold.new.len()));
        }
    };
    let (mut old_rows, mut new_rows) = (old_lines, new_lines);
    for hunk in hunks {
        fold_until(hunk.old.start, &mut left, &mut right);
        let (old, new) = (hunk.old.len() as u32, hunk.new.len() as u32);
        match old.cmp(&new) {
            Ordering::Less => {
                left.push(empty(hunk.old.end, new - old, missing));
                old_rows += new - old;
            }
            Ordering::Greater => {
                right.push(empty(hunk.new.end, old - new, missing));
                new_rows += old - new;
            }
            Ordering::Equal => {}
        }
    }
    fold_until(u32::MAX, &mut left, &mut right);
    match old_rows.cmp(&new_rows) {
        Ordering::Less => left.push(empty(old_lines, new_rows - old_rows, None)),
        Ordering::Greater => right.push(empty(new_lines, old_rows - new_rows, None)),
        Ordering::Equal => {}
    }
    (left, right)
}

/// The folds in the unified text.
pub fn unified_folds(hunks: &[Hunk], folds: &[Fold]) -> Vec<Gap> {
    folds
        .iter()
        .map(|fold| {
            let added: usize = hunks
                .iter()
                .take_while(|hunk| hunk.old.start < fold.old.start)
                .map(|hunk| hunk.new.len())
                .sum();
            fold_gap(fold.old.start + added as u32, fold.old.len())
        })
        .collect()
}

/// The blocks after an edit, until the diff of the new text comes: `lines` more lines (or fewer)
/// above `line`, where the caret went.
pub fn moved(hunks: &[Hunk], line: u32, lines: i64) -> Vec<Hunk> {
    let first = line.saturating_sub(lines.max(0) as u32);
    let shift = |at: u32| (i64::from(at) + lines).max(0) as u32;
    hunks
        .iter()
        .cloned()
        .map(|mut hunk| {
            if hunk.new.start > first {
                hunk.new.start = shift(hunk.new.start);
            }
            if hunk.new.end > first {
                hunk.new.end = shift(hunk.new.end).max(hunk.new.start);
            }
            hunk
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;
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
    fn what_did_not_change_folds_but_for_the_lines_around_a_block() {
        // The mockup's file: 9 lines above, 7 between, and the rest.
        let hunks = [
            hunk(12..12, 12..13),
            hunk(16..18, 17..19),
            hunk(31..33, 32..34),
        ];
        let folds = folds(&hunks, 37, 38);
        let hidden: Vec<_> = folds.iter().map(|fold| fold.old.clone()).collect();
        assert_eq!(hidden, [0..9, 21..28]);
        assert_eq!(folds[1].new, 22..29);
        // Six lines on each side of a block: three stay around it, three aren't worth a fold.
        assert!(super::folds(&[hunk(6..7, 6..7)], 13, 13).is_empty());
        assert!(super::folds(&[], 100, 100).is_empty());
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
        let (left, right) = level(&hunks, &folds, 80, 79, None);
        let (old, new) = (rows(80, left), rows(79, right));
        assert_eq!(old.row_count(), new.row_count());
        for (before, after) in [(9, 9), (10, 11), (29, 30), (34, 33), (51, 50)] {
            assert_eq!(old.line_to_row(before), new.line_to_row(after), "{before}");
        }
        // A file that lost its last line break is as long as the other one.
        let (left, right) = level(&[], &[], 5, 6, None);
        assert_eq!((left.len(), right.len()), (1, 0));
    }

    #[test]
    fn the_unified_text_folds_the_same_lines() {
        let hunks = [hunk(10..12, 10..11)];
        let folds = folds(&hunks, 40, 39);
        let gaps = unified_folds(&hunks, &folds);
        let places: Vec<_> = gaps.iter().map(|gap| (gap.line, gap.hides)).collect();
        // Old lines 0–6; then 15–39, after the added line.
        assert_eq!(places, [(0, 7), (16, 25)]);
    }

    #[test]
    fn blocks_follow_an_edit_until_the_diff_comes() {
        let hunks = [hunk(2..3, 2..3), hunk(10..11, 10..12)];
        // A line break typed on line 5: the caret is on line 6.
        assert_eq!(
            moved(&hunks, 6, 1),
            [hunk(2..3, 2..3), hunk(10..11, 11..13)]
        );
        // Inside the block: it grows. A line taken away before it: it goes up.
        assert_eq!(moved(&hunks, 11, 1)[1].new, 10..13);
        assert_eq!(moved(&hunks, 5, -1)[1].new, 9..11);
    }
}
