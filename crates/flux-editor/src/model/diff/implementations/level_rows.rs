//! Keeping the sides level: a side with fewer rows of a line or of a block gets empty ones where the
//! other one's go on, so that everything after it is on the same row on both sides.

use std::cmp::Ordering;
use std::ops::Range;

use flux_git::Hunk;
use gpui::Background;

use crate::model::diff::implementations::folding::fold_gap;
use crate::model::diff::{Fold, Levels, Side};
use crate::wrap::{Gap, WrapMap};

/// What the empty rows are filled with.
type Fill = Option<Background>;

/// The empty rows of the sides, whose lines wrap as `old` and `new` say: a row for each of `folds`
/// (filled with `folded`), what a line of a block lacks beside a longer one (filled with the block's
/// color on that side, `color`), the rows a block lacks on a side (filled with `missing`), and what
/// makes the sides as long as each other: at the end, and before a block while the diff is behind an
/// edit.
pub fn level(
    hunks: &[Hunk],
    folds: &[Fold],
    (old, new): (&WrapMap, &WrapMap),
    color: impl Fn(usize, Side) -> Fill,
    missing: Fill,
    folded: Fill,
) -> Levels {
    let mut levels = Levels::default();
    // Empty rows after the lines of the side that take fewer rows; how many both take then.
    let even = |levels: &mut Levels, old_lines: Range<u32>, new_lines: Range<u32>, fills| {
        let (left_fill, right_fill): (Fill, Fill) = fills;
        let (left, right) = (rows(old, &old_lines), rows(new, &new_lines));
        match left.cmp(&right) {
            Ordering::Less => {
                let gap = empty(old_lines.end, right - left, left_fill);
                levels.left.push(gap);
            }
            Ordering::Greater => {
                let gap = empty(new_lines.end, left - right, right_fill);
                levels.right.push(gap);
            }
            Ordering::Equal => {}
        }
        left.max(right)
    };
    let mut folds = folds.iter().peekable();
    let mut fold_until = |levels: &mut Levels, line: u32| {
        while let Some(fold) = folds.next_if(|fold| fold.old.start < line) {
            let hides = fold.old.len();
            levels.left.push(fold_gap(fold.old.start, hides, folded));
            levels.right.push(fold_gap(fold.new.start, hides, folded));
        }
    };
    let (mut old_at, mut new_at) = (0, 0);
    for (index, hunk) in hunks.iter().enumerate() {
        fold_until(&mut levels, hunk.old.start);
        let before = (old_at..hunk.old.start, new_at..hunk.new.start);
        even(&mut levels, before.0, before.1, (None, None));
        // Line by line while both sides have one: each pair starts on one row.
        let pairs = match wrapped(old, &hunk.old) || wrapped(new, &hunk.new) {
            true => hunk.old.len().min(hunk.new.len()) as u32,
            false => 0,
        };
        let colors = (color(index, Side::Left), color(index, Side::Right));
        let mut height = 0;
        for at in 0..pairs {
            let (old_line, new_line) = (hunk.old.start + at, hunk.new.start + at);
            let lines = (old_line..old_line + 1, new_line..new_line + 1);
            height += even(&mut levels, lines.0, lines.1, colors);
        }
        let rest = (
            hunk.old.start + pairs..hunk.old.end,
            hunk.new.start + pairs..hunk.new.end,
        );
        height += even(&mut levels, rest.0, rest.1, (missing, missing));
        levels.heights.push(height);
        (old_at, new_at) = (hunk.old.end, hunk.new.end);
    }
    fold_until(&mut levels, u32::MAX);
    let after = (
        old_at..old.line_count() as u32,
        new_at..new.line_count() as u32,
    );
    even(&mut levels, after.0, after.1, (None, None));
    levels
}

/// `rows` empty rows before `line`.
fn empty(line: u32, rows: usize, fill: Fill) -> Gap {
    Gap {
        line: line as usize,
        hides: 0,
        rows,
        fill,
    }
}

/// How many rows `lines` take in the text alone.
fn rows(map: &WrapMap, lines: &Range<u32>) -> usize {
    let start = map.row_in_text(lines.start as usize);
    map.row_in_text(lines.end as usize).saturating_sub(start)
}

/// Whether some of `lines` take more than a row.
fn wrapped(map: &WrapMap, lines: &Range<u32>) -> bool {
    rows(map, lines) > lines.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::diff::folds;
    use flux_core::Rope;

    fn hunk(old: Range<u32>, new: Range<u32>) -> Hunk {
        Hunk { old, new }
    }

    fn no_color(_: usize, _: Side) -> Fill {
        None
    }

    /// The rows of a text of `lines` lines, a row each.
    fn text(lines: usize) -> WrapMap {
        let mut map = WrapMap::default();
        map.reset(&Rope::from_str(&vec!["x"; lines].join("\n")));
        map
    }

    /// The rows of a text whose lines take as many rows as `rows` says: a word is a row wide.
    fn wrapping(rows: &[usize]) -> WrapMap {
        let words = |&rows: &usize| "paragraph ".repeat(rows);
        let lines: Vec<String> = rows.iter().map(words).collect();
        WrapMap::wrapped_at(&Rope::from_str(&lines.join("\n")), 10.)
    }

    /// Both sides with their empty rows.
    fn placed(old: WrapMap, new: WrapMap, levels: &Levels) -> (WrapMap, WrapMap) {
        let place = |mut map: WrapMap, gaps: &[Gap]| {
            map.set_gaps(gaps.into());
            map
        };
        (place(old, &levels.left), place(new, &levels.right))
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
        let (old, new) = (text(80), text(79));
        let levels = level(&hunks, &folds, (&old, &new), no_color, None, None);
        assert_eq!(levels.heights, [1, 4, 1]);
        let (old, new) = placed(old, new, &levels);
        assert_eq!(old.row_count(), new.row_count());
        for (before, after) in [(9, 9), (10, 11), (29, 30), (34, 33), (51, 50)] {
            assert_eq!(old.line_to_row(before), new.line_to_row(after), "{before}");
        }
        // A file that lost its last line break is as long as the other one.
        let levels = level(&[], &[], (&text(5), &text(6)), no_color, None, None);
        assert_eq!((levels.left.len(), levels.right.len()), (1, 0));
    }

    #[test]
    fn a_block_starts_level_when_the_lines_before_it_do_not_match() {
        // Two lines typed above the second block, and the diff hasn't come yet.
        let hunks = [hunk(5..6, 5..6), hunk(20..21, 22..23)];
        let (old, new) = (text(30), text(32));
        let levels = level(&hunks, &[], (&old, &new), no_color, None, None);
        let (old, new) = placed(old, new, &levels);
        assert_eq!(old.line_to_row(20), new.line_to_row(22));
        assert_eq!(old.row_count(), new.row_count());
    }

    #[test]
    fn lines_that_wrap_differently_start_level_all_the_same() {
        // The first line of the block takes three rows on the left and one on the right, the second
        // one and two; the third is only on the right and takes two.
        let (old, new) = (wrapping(&[1, 3, 1, 2]), wrapping(&[1, 1, 2, 2, 2]));
        let hunks = [hunk(1..3, 1..4)];
        let fills = [0.1, 0.2, 0.3].map(|alpha| Some(gpui::hsla(0., 0., 0., alpha).into()));
        let color = |_, side| match side {
            Side::Left => fills[0],
            Side::Right => fills[1],
        };
        let levels = level(&hunks, &[], (&old, &new), color, fills[2], None);
        assert_eq!(levels.heights, [3 + 2 + 2]);
        // What a line lacks goes on in its color; what the side has no line for doesn't.
        let gaps = |gaps: &[Gap]| -> Vec<(usize, usize, Fill)> {
            gaps.iter()
                .map(|gap| (gap.line, gap.rows, gap.fill))
                .collect()
        };
        assert_eq!(gaps(&levels.left), [(3, 1, fills[0]), (3, 2, fills[2])]);
        assert_eq!(gaps(&levels.right), [(2, 2, fills[1])]);
        let (old, new) = placed(old, new, &levels);
        for (before, after) in [(0, 0), (1, 1), (2, 2), (3, 4)] {
            assert_eq!(old.line_to_row(before), new.line_to_row(after), "{before}");
        }
        assert_eq!(old.row_count(), new.row_count());
    }

    #[test]
    fn a_fold_hides_all_the_rows_of_its_lines() {
        let mut rows = [2; 30];
        rows[20] = 1;
        let (old, new) = (wrapping(&rows), wrapping(&[2; 30]));
        let hunks = [hunk(20..21, 20..21)];
        let folds = folds(&hunks, 30, 30);
        let levels = level(&hunks, &folds, (&old, &new), no_color, None, None);
        let (old, new) = placed(old, new, &levels);
        // A bar, three lines of two rows, the block, three lines, a bar.
        assert_eq!(old.line_to_row(20), 1 + 6);
        assert_eq!(new.line_to_row(20), 1 + 6);
        assert_eq!(old.line_to_row(21), 1 + 6 + 2);
        assert_eq!((old.row_count(), new.row_count()), (16, 16));
    }
}
