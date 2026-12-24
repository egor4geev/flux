//! Keeping the three panes level: a pane with fewer lines of a block gets empty rows where the longest one goes on.

use gpui::Background;

use crate::model::merge::{Block, Levels, Pane, Side};
use crate::wrap::Gap;

/// The empty rows of the panes, `lines` lines long each. `fill` — what a block's own empty rows are filled with on a
/// pane.
pub fn level(
    blocks: &[Block],
    lines: [u32; 3],
    fill: impl Fn(usize, Pane) -> Option<Background>,
) -> Levels {
    let mut levels = Levels::default();
    let mut row = 0;
    // Where each pane is, and where the text after the last block starts.
    let mut at = [0u32; 3];
    let mut even = |levels: &mut Levels,
                    ends: [u32; 3],
                    counts: [u32; 3],
                    fill: &dyn Fn(Pane) -> Option<Background>| {
        let most = counts.into_iter().max().unwrap_or_default();
        for (index, pane) in Pane::ALL.into_iter().enumerate() {
            if counts[index] < most {
                levels.gaps[index].push(Gap {
                    line: ends[index] as usize,
                    hides: 0,
                    rows: (most - counts[index]) as usize,
                    fill: fill(pane),
                });
            }
        }
        let start = row;
        row += most as usize;
        (start, most as usize)
    };
    let between = |from: [u32; 3], to: [u32; 3]| [0, 1, 2].map(|i| to[i].saturating_sub(from[i]));
    for (index, block) in blocks.iter().enumerate() {
        let ranges = [
            block.lines(Side::Left),
            &block.result,
            block.lines(Side::Right),
        ];
        let starts = ranges.map(|range| range.start);
        // The lines before it are the same on all panes, unless they were typed over in the result.
        even(&mut levels, starts, between(at, starts), &|_| None);
        let ends = ranges.map(|range| range.end);
        let place = even(&mut levels, ends, between(starts, ends), &|pane| {
            fill(index, pane)
        });
        levels.blocks.push(place);
        at = ends;
    }
    even(&mut levels, lines, between(at, lines), &|_| None);
    levels
}

#[cfg(test)]
mod tests {
    use flux_core::Rope;

    use super::*;
    use crate::model::merge::MergeModel;
    use crate::wrap::WrapMap;

    /// The rows of the panes, with their gaps.
    fn maps(model: &MergeModel, texts: [&str; 3]) -> (Levels, [WrapMap; 3]) {
        let ropes = texts.map(Rope::from_str);
        let lines = [0, 1, 2].map(|i| ropes[i].len_lines() as u32);
        let levels = level(&model.blocks, lines, |_, _| None);
        let maps = [0, 1, 2].map(|i| {
            let mut map = WrapMap::default();
            map.reset(&ropes[i]);
            map.set_gaps(levels.gaps[i].clone().into());
            map
        });
        (levels, maps)
    }

    #[test]
    fn a_block_takes_as_many_rows_as_its_longest_side() {
        let (base, ours, theirs) = (
            "a\nb\nc\nd\ne\nf\n",
            "a\nX\nX2\nX3\nc\nd\ne\nf\n",
            "a\nY\nc\nd\nf\nnew\n",
        );
        let model = MergeModel::new(base, ours, theirs);
        let (levels, maps) = maps(&model, [ours, &model.initial, theirs]);
        // The conflict: three rows; the deletion of "e": one; the line at the end: one.
        assert_eq!(levels.blocks, [(1, 3), (6, 1), (8, 1)]);
        let counts = [0, 1, 2].map(|i| maps[i].row_count());
        assert_eq!(counts, [counts[0]; 3]);
        // "c" and "f" are on the same row everywhere.
        assert_eq!(maps[0].line_to_row(4), 4);
        assert_eq!(maps[1].line_to_row(2), 4);
        assert_eq!(maps[2].line_to_row(2), 4);
        assert_eq!(maps[0].line_to_row(7), maps[2].line_to_row(4));
    }

    #[test]
    fn lines_typed_between_the_blocks_keep_the_next_one_level() {
        let (base, ours, theirs) = ("a\nb\nc\nd\n", "a\nb\nc\nX\n", "a\nb\nc\nY\n");
        let mut model = MergeModel::new(base, ours, theirs);
        // Two lines typed in the result above the conflict.
        model.blocks[0].result = 5..6;
        let (levels, maps) = maps(&model, [ours, "a\n1\n2\nb\nc\nd\n", theirs]);
        assert_eq!(levels.blocks, [(5, 1)]);
        assert_eq!(maps[0].line_to_row(3), 5);
        assert_eq!(maps[1].line_to_row(5), 5);
        assert_eq!(maps[0].row_count(), maps[1].row_count());
    }
}
