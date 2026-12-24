//! Folding what didn't change: which lines go, and which of them were opened.

use std::ops::Range;

use flux_git::Hunk;

use crate::model::diff::Fold;
use crate::wrap::Gap;
use gpui::Background;

/// The lines that stay in sight around a block, and around the caret where it went into a fold.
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

/// `folds` without the lines that were `opened` (of the left side, in order): what is left of a fold
/// stays one while it is long enough.
pub fn still_folded(folds: Vec<Fold>, opened: &[Range<u32>]) -> Vec<Fold> {
    if opened.is_empty() {
        return folds;
    }
    let mut left = Vec::with_capacity(folds.len());
    for fold in folds {
        let first = opened.partition_point(|lines| lines.end <= fold.old.start);
        let mut start = fold.old.start;
        let mut keep = |start: u32, end: u32| {
            if end >= start + LEAST {
                let new = |line: u32| fold.new.start + (line - fold.old.start);
                left.push(Fold {
                    old: start..end,
                    new: new(start)..new(end),
                });
            }
        };
        for lines in &opened[first..] {
            if lines.start >= fold.old.end {
                break;
            }
            keep(start, lines.start.max(start));
            start = lines.end.clamp(start, fold.old.end);
        }
        keep(start, fold.old.end);
    }
    left
}

/// Adds `lines` to the `opened` ones, which stay in order and apart from each other.
pub fn open(opened: &mut Vec<Range<u32>>, lines: Range<u32>) {
    let first = opened.partition_point(|range| range.end < lines.start);
    let last = opened.partition_point(|range| range.start <= lines.end);
    let touched = &opened[first..last];
    let start = touched
        .first()
        .map_or(lines.start, |range| range.start.min(lines.start));
    let end = touched
        .last()
        .map_or(lines.end, |range| range.end.max(lines.end));
    opened.splice(first..last, std::iter::once(start..end));
}

/// `lines` with those that stay in sight around them.
pub fn around(lines: Range<u32>) -> Range<u32> {
    lines.start.saturating_sub(AROUND)..lines.end.saturating_add(AROUND)
}

/// The row a fold takes on a side: `line` and the lines it `hides`.
pub fn fold_gap(line: u32, hides: usize, fill: Option<Background>) -> Gap {
    Gap {
        line: line as usize,
        hides,
        rows: 1,
        fill,
    }
}

/// The folds in the unified text.
pub fn unified_folds(hunks: &[Hunk], folds: &[Fold], fill: Option<Background>) -> Vec<Gap> {
    let (mut added, mut next) = (0, 0);
    folds
        .iter()
        .map(|fold| {
            while let Some(hunk) = hunks.get(next)
                && hunk.old.start < fold.old.start
            {
                added += hunk.new.len() as u32;
                next += 1;
            }
            fold_gap(fold.old.start + added, fold.old.len(), fill)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(old: Range<u32>, new: Range<u32>) -> Hunk {
        Hunk { old, new }
    }

    fn hidden(folds: &[Fold]) -> Vec<Range<u32>> {
        folds.iter().map(|fold| fold.old.clone()).collect()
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
        assert_eq!(hidden(&folds), [0..9, 21..28]);
        assert_eq!(folds[1].new, 22..29);
        // Six lines on each side of a block: three stay around it, three aren't worth a fold.
        assert!(super::folds(&[hunk(6..7, 6..7)], 13, 13).is_empty());
        assert!(super::folds(&[], 100, 100).is_empty());
    }

    #[test]
    fn an_opened_part_leaves_what_is_long_enough_folded() {
        let whole = vec![Fold {
            old: 10..40,
            new: 12..42,
        }];
        let folded = |opened: &[Range<u32>]| -> Vec<(u32, u32)> {
            let folds = still_folded(whole.clone(), opened);
            let lines = |fold: &Fold| (fold.old.start, fold.old.end);
            folds.iter().map(lines).collect()
        };
        // The caret went into it from above: it goes on after the lines around the caret.
        assert_eq!(folded(&[7..14, 60..70]), [(14, 40)]);
        // In the middle: two folds; the lines on the right go with them.
        let middle = 20..27;
        let split = still_folded(whole.clone(), std::slice::from_ref(&middle));
        assert_eq!(hidden(&split), [10..20, 27..40]);
        assert_eq!(split[1].new, 29..42);
        // Three lines left at the top aren't a fold; opened whole, there is none.
        assert_eq!(folded(&[13..20, 60..70]), [(20, 40)]);
        assert!(folded(&[0..10, 10..40]).is_empty());
    }

    #[test]
    fn opened_lines_join() {
        let mut opened = Vec::new();
        for lines in [20..25, 5..9, 24..30, 9..12, 40..41] {
            open(&mut opened, lines);
        }
        assert_eq!(opened, [5..12, 20..30, 40..41]);
        open(&mut opened, 0..100);
        assert_eq!(opened, std::slice::from_ref(&(0..100)));
        assert_eq!(around(1..2), 0..5);
    }

    #[test]
    fn the_unified_text_folds_the_same_lines() {
        let hunks = [hunk(10..12, 10..11)];
        let folds = folds(&hunks, 40, 39);
        let gaps = unified_folds(&hunks, &folds, None);
        let places: Vec<_> = gaps.iter().map(|gap| (gap.line, gap.hides)).collect();
        // Old lines 0–6; then 15–39, after the added line.
        assert_eq!(places, [(0, 7), (16, 25)]);
    }
}
