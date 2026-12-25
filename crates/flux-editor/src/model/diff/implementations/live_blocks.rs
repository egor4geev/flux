//! The blocks over the texts as they are now: moved by the edits the diff hasn't seen yet, and the
//! block a line is in.

use std::ops::Range;

use flux_git::Hunk;

use crate::model::diff::Spot;

/// The blocks after an edit, until the diff of the new text comes: `lines` more lines (or fewer)
/// above `line`, where the caret went.
pub fn moved(hunks: &[Hunk], line: u32, lines: i64) -> Vec<Hunk> {
    let first = line.saturating_sub(lines.max(0) as u32);
    // What was in the lines taken away is where they were.
    let shift = |at: u32| (i64::from(at) + lines).max(i64::from(first)) as u32;
    hunks
        .iter()
        .cloned()
        .map(|mut hunk| {
            if hunk.new.start > first {
                hunk.new.start = shift(hunk.new.start);
            }
            if hunk.new.end > first {
                hunk.new.end = shift(hunk.new.end);
            }
            hunk
        })
        .collect()
}

/// The blocks right after block `index` was reverted, until the diff comes: its lines on the right
/// are the left ones, `now`.
pub fn reverted(hunks: &[Hunk], index: usize, now: Range<u32>) -> Vec<Hunk> {
    let mut hunks = hunks.to_vec();
    let Some(hunk) = hunks.get_mut(index) else {
        return hunks;
    };
    let more = i64::from(now.end) - i64::from(hunk.new.end);
    hunk.new = now;
    for hunk in &mut hunks[index + 1..] {
        let shift = |at: u32| (i64::from(at) + more).max(0) as u32;
        hunk.new = shift(hunk.new.start)..shift(hunk.new.end);
    }
    hunks
}

/// Where `line` is; `from_old` — it is a line of the left side.
pub fn spot(hunks: &[Hunk], line: u32, from_old: bool) -> Spot {
    let side = |hunk: &Hunk| match from_old {
        true => hunk.old.clone(),
        false => hunk.new.clone(),
    };
    let next = hunks.partition_point(|hunk| side(hunk).start <= line);
    let Some(index) = next.checked_sub(1) else {
        return Spot::Same { old: line, next };
    };
    let lines = side(&hunks[index]);
    if lines.contains(&line) || (lines.is_empty() && lines.start == line) {
        return Spot::Block(index);
    }
    Spot::Same {
        old: hunks[index].old.end + (line - lines.end),
        next,
    }
}

/// The block to go to of `count`: next to the caret's place, or — the caret wasn't touched yet — to
/// the `current` one; past the last one, the first.
pub fn next_block(caret: Option<Spot>, current: usize, count: usize, forward: bool) -> usize {
    let (before, after) = match caret {
        Some(Spot::Same { next, .. }) => (next + count - 1, next),
        Some(Spot::Block(index)) => (index + count - 1, index + 1),
        None => (current + count - 1, current + 1),
    };
    (if forward { after } else { before }) % count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(old: Range<u32>, new: Range<u32>) -> Hunk {
        Hunk { old, new }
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
        // Taken away with the lines around it.
        assert_eq!(moved(&hunks, 10, -8)[1].new, 10..10);
        assert_eq!(moved(&hunks, 7, -9)[1].new, 7..7);
    }

    #[test]
    fn blocks_after_a_reverted_one_are_where_their_lines_went() {
        let hunks = [hunk(4..4, 4..7), hunk(10..12, 13..14)];
        // Three added lines taken out.
        assert_eq!(
            reverted(&hunks, 0, 4..4),
            [hunk(4..4, 4..4), hunk(10..12, 10..11)]
        );
        // Two lines back in place of one.
        assert_eq!(reverted(&hunks, 1, 13..15)[1].new, 13..15);
    }

    #[test]
    fn a_line_is_in_a_block_or_between_them() {
        let hunks = [hunk(4..4, 4..7), hunk(10..12, 13..13)];
        assert_eq!(spot(&hunks, 0, false), Spot::Same { old: 0, next: 0 });
        assert_eq!(spot(&hunks, 5, false), Spot::Block(0));
        assert_eq!(spot(&hunks, 7, false), Spot::Same { old: 4, next: 1 });
        // On the left: the line the added ones came before; and where the right side lacks lines.
        assert_eq!(spot(&hunks, 4, true), Spot::Block(0));
        assert_eq!(spot(&hunks, 13, false), Spot::Block(1));
        assert_eq!(spot(&hunks, 14, false), Spot::Same { old: 13, next: 2 });
    }

    #[test]
    fn the_next_difference_goes_around() {
        let between = Some(Spot::Same { old: 20, next: 1 });
        assert_eq!(next_block(between, 0, 3, true), 1);
        assert_eq!(next_block(between, 2, 3, false), 0);
        assert_eq!(next_block(Some(Spot::Block(2)), 0, 3, true), 0);
        assert_eq!(next_block(Some(Spot::Block(0)), 1, 3, false), 2);
        // The view as it opened: the first block is the current one.
        assert_eq!(next_block(None, 0, 3, true), 1);
        assert_eq!(next_block(None, 0, 1, true), 0);
        // After the last block, and before the first.
        let after = Some(Spot::Same { old: 90, next: 3 });
        assert_eq!(next_block(after, 0, 3, true), 0);
        assert_eq!(next_block(after, 0, 3, false), 2);
    }
}
