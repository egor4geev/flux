use std::collections::BTreeSet;
use std::ops::Range;

use flux_core::{Assoc, Rope, TextChange};
use flux_git::{Chunk, ChunkKind};

use crate::model::merge::{
    Block, MergeModel, Pane, Progress, Side, Spot, Take, block_text, char_of_line, end_line, join,
    line_count, line_ranges, start_line, touches,
};

impl MergeModel {
    pub fn new(base: &str, ours: &str, theirs: &str) -> Self {
        let chunks = flux_git::merge3(base, ours, theirs);
        // A change of one side waits for a decision as a conflict does: the base is there meanwhile.
        let undecided: Vec<Chunk> = chunks
            .iter()
            .map(|chunk| Chunk {
                kind: match chunk.kind {
                    ChunkKind::Both => ChunkKind::Both,
                    _ => ChunkKind::Conflict,
                },
                ..chunk.clone()
            })
            .collect();
        let (initial, ranges) = flux_git::initial_result(base, ours, theirs, &undecided);
        let blocks = chunks
            .into_iter()
            .zip(ranges)
            .map(|(chunk, range)| Block::new(chunk, range))
            .collect();
        Self {
            base_lines: line_ranges(base),
            ours_lines: line_ranges(ours),
            theirs_lines: line_ranges(theirs),
            base: base.to_string(),
            ours: ours.to_string(),
            theirs: theirs.to_string(),
            blocks,
            initial,
        }
    }

    /// The lines of a side's text.
    pub fn side_text(&self, block: &Block, side: Side) -> &str {
        match side {
            Side::Left => flux_git::merge3::lines(&self.ours, &self.ours_lines, &block.chunk.ours),
            Side::Right => {
                flux_git::merge3::lines(&self.theirs, &self.theirs_lines, &block.chunk.theirs)
            }
        }
    }

    pub fn base_text(&self, block: &Block) -> &str {
        flux_git::merge3::lines(&self.base, &self.base_lines, &block.chunk.base)
    }

    /// The text a block has in the result after taking `order` (the base when nothing is taken).
    pub fn expected(&self, block: &Block, order: &[Side]) -> String {
        if order.is_empty() {
            return self.base_text(block).to_string();
        }
        let mut text = String::new();
        for side in order {
            text = join(&text, self.side_text(block, *side));
        }
        text
    }

    pub fn progress(&self) -> Progress {
        let waiting = || self.blocks.iter().filter(|block| block.pending());
        let conflicts = waiting().filter(|block| block.is_conflict()).count();
        match (conflicts, waiting().count()) {
            (0, 0) => Progress::Done,
            (0, changes) => Progress::Changes(changes),
            (conflicts, _) => Progress::Conflicts(conflicts),
        }
    }

    /// How many blocks still need a decision.
    pub fn unresolved(&self) -> usize {
        self.blocks.iter().filter(|block| block.pending()).count()
    }

    /// Something was decided, or typed into the result.
    pub fn touched(&self, result: &Rope) -> bool {
        let decided = self.blocks.iter().any(|block| {
            block.edited
                || [Side::Left, Side::Right].into_iter().any(|side| {
                    block.changed_on(side)
                        && block.chunk.kind != ChunkKind::Both
                        && block.take(side) != Take::Pending
                })
        });
        decided || *result != self.initial.as_str()
    }

    /// The block to go to from `spot`: the next (previous) one that waits, around; with everything decided, any.
    pub fn step(&self, spot: Spot, forward: bool) -> Option<usize> {
        let any = self.unresolved() == 0;
        let stops = || (0..self.blocks.len()).filter(|&at| any || self.blocks[at].pending());
        match forward {
            true => stops()
                .find(|&at| at > spot.index || at == spot.index && !spot.on)
                .or_else(|| stops().next()),
            false => stops()
                .rev()
                .find(|&at| at < spot.index)
                .or_else(|| stops().next_back()),
        }
    }

    /// Where the work starts: the first conflict, or the first change of one side.
    pub fn first_stop(&self) -> Option<usize> {
        let first = |conflict: bool| {
            self.blocks
                .iter()
                .position(|block| block.pending() && block.is_conflict() == conflict)
        };
        first(true).or_else(|| first(false))
    }

    /// The edit that takes `side` of block `index` into the result: the characters of `result` to
    /// replace, the new text, and the block's lines after it. `None` — the side is decided already.
    /// The first side taken replaces the block's lines; the second goes after the first.
    pub fn take_edit(
        &self,
        index: usize,
        side: Side,
        result: &Rope,
    ) -> Option<(Range<usize>, String, Range<u32>)> {
        let block = self.blocks.get(index)?;
        if !block.offers(side) {
            return None;
        }
        let text = self.side_text(block, side);
        let start = char_of_line(result, block.result.start);
        let end = char_of_line(result, block.result.end);
        let first = block.result.start;
        if block.take(side.other()) == Take::Applied {
            let current = result.slice(start..end).to_string();
            let added = join(&current, text);
            let insert = added[current.len()..].to_string();
            let lines = first..first + line_count(&added);
            Some((end..end, insert, lines))
        } else {
            let lines = first..first + line_count(text);
            Some((start..end, before_more(text, end, result), lines))
        }
    }

    /// The edits that make every block what it is on `side`; what was typed between the blocks stays.
    pub fn take_all_edits(&self, side: Side, result: &Rope) -> Vec<(Range<usize>, String)> {
        self.blocks
            .iter()
            .filter_map(|block| {
                let start = char_of_line(result, block.result.start);
                let end = char_of_line(result, block.result.end).max(start);
                let text = before_more(self.side_text(block, side), end, result);
                (result.slice(start..end) != text.as_str()).then_some((start..end, text))
            })
            .collect()
    }

    /// Every block took `side` whole (its text is in the result already: [`Self::take_all_edits`]).
    pub fn applied_all(&mut self, side: Side) {
        let mut shift = 0i64;
        for block in &mut self.blocks {
            let count = block.lines(side).len() as i64;
            let start = (i64::from(block.result.start) + shift).max(0) as u32;
            shift += count - block.result.len() as i64;
            block.result = start..start + count as u32;
            block.merged = None;
            block.edited = false;
            if block.chunk.kind == ChunkKind::Both {
                continue;
            }
            block.set_take(side.other(), Take::Ignored);
            let taken = block.changed_on(side);
            block.set_take(side, if taken { Take::Applied } else { Take::Ignored });
            block.order = if taken { vec![side] } else { Vec::new() };
        }
    }

    /// The block took `side` (its text is in the result already: [`Self::take_edit`]).
    pub fn applied(&mut self, index: usize, side: Side, lines: Range<u32>) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.set_take(side, Take::Applied);
            block.order.push(side);
            block.result = lines;
        }
    }

    /// The block leaves `side` out.
    pub fn ignore(&mut self, index: usize, side: Side) {
        if let Some(block) = self.blocks.get_mut(index)
            && block.take(side) == Take::Pending
        {
            block.set_take(side, Take::Ignored);
        }
    }

    /// The words of both sides were merged into the block: its text is `merged` (in the result already).
    pub fn merged(&mut self, index: usize, merged: String, lines: Range<u32>) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.left = Take::Applied;
            block.right = Take::Applied;
            block.order = vec![Side::Left, Side::Right];
            block.merged = Some(merged);
            block.result = lines;
        }
    }

    /// The blocks follow the edits of the result (`changes` in order; `text` — the result after the
    /// last one); blocks the edits touched are recognized again (undo, redo, typing a side's text).
    pub fn follow_edits(&mut self, changes: &[TextChange], text: &Rope) {
        for index in self.follow(changes, text) {
            self.recognize(index, text);
        }
    }

    /// Moves the blocks' lines through the edits; returns the blocks the edits touched.
    pub fn follow(&mut self, changes: &[TextChange], text: &Rope) -> BTreeSet<usize> {
        let mut touched = BTreeSet::new();
        for (index, change) in changes.iter().enumerate() {
            let after = changes.get(index + 1).map_or(text, |next| &next.old_text);
            for (at, block) in self.blocks.iter_mut().enumerate() {
                let old = &change.old_text;
                let start = char_of_line(old, block.result.start);
                let end = char_of_line(old, block.result.end);
                let empty = start == end;
                if touches(&change.changes, start, end) {
                    touched.insert(at);
                }
                let new_start = change.changes.map_pos(start, Assoc::Before);
                // An empty block takes what is typed at its place.
                let assoc = if empty { Assoc::After } else { Assoc::Before };
                let new_end = change.changes.map_pos(end, assoc);
                let first = start_line(after, new_start);
                let last = end_line(after, new_end).max(first);
                block.result = first..last;
            }
        }
        touched
    }

    /// A block's text matches a state it could be in: it takes that state (undo of a taken side
    /// brings the base back — the side is pending again; redo takes it again).
    fn recognize(&mut self, index: usize, text: &Rope) {
        let Some(block) = self.blocks.get(index) else {
            return;
        };
        if block.chunk.kind == ChunkKind::Both {
            return;
        }
        let current = block_text(text, &block.result);
        let now = match &block.merged {
            Some(merged) => merged.clone(),
            None => self.expected(block, &block.order),
        };
        if current == now {
            self.blocks[index].edited = false;
            return;
        }
        let candidates: [&[Side]; 5] = [
            &[],
            &[Side::Left],
            &[Side::Right],
            &[Side::Left, Side::Right],
            &[Side::Right, Side::Left],
        ];
        let found = candidates
            .iter()
            .filter(|order| order.iter().all(|side| block.changed_on(*side)))
            .find(|order| self.expected(block, order) == current)
            .map(|order| order.to_vec());
        let Some(order) = found else {
            // Something of the user's own.
            self.blocks[index].edited = true;
            return;
        };
        let block = &mut self.blocks[index];
        for side in [Side::Left, Side::Right] {
            let take = if order.contains(&side) {
                Take::Applied
            } else if !block.changed_on(side)
                || block.take(side) == Take::Ignored && !order.is_empty()
            {
                Take::Ignored
            } else {
                // Undone to the base: both sides are to be decided again.
                Take::Pending
            };
            block.set_take(side, take);
        }
        block.order = order;
        block.merged = None;
        block.edited = false;
    }

    /// The block at a line of a pane (in the result, or on a side), if any; an empty block counts at
    /// the line it is before.
    pub fn block_at(&self, pane: Pane, line: u32) -> Option<usize> {
        self.blocks.iter().position(|block| {
            let range = match pane {
                Pane::Left => &block.chunk.ours,
                Pane::Result => &block.result,
                Pane::Right => &block.chunk.theirs,
            };
            range.contains(&line) || (range.is_empty() && range.start == line)
        })
    }

    /// Where a line of a pane is among the blocks.
    pub fn spot(&self, pane: Pane, line: u32) -> Spot {
        match self.block_at(pane, line) {
            Some(index) => Spot { index, on: true },
            None => Spot {
                index: self.blocks.partition_point(|block| {
                    let range = match pane.side() {
                        Some(side) => block.lines(side),
                        None => &block.result,
                    };
                    range.start <= line
                }),
                on: false,
            },
        }
    }
}

/// `text` as it goes before character `end` of the result: on lines of its own when more comes after it.
fn before_more(text: &str, end: usize, result: &Rope) -> String {
    match text.is_empty() || text.ends_with('\n') || end >= result.len_chars() {
        true => text.to_string(),
        false => format!("{text}\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::merge::Tone;
    use flux_core::ChangeSet;

    /// Replaces characters `from..to` of `text` with `insert`: the change and the text after it.
    fn edit(text: &Rope, from: usize, to: usize, insert: &str) -> (TextChange, Rope) {
        let changes = ChangeSet::from_changes(text.len_chars(), [(from, to, Some(insert.into()))]);
        let mut after = text.clone();
        changes.apply(&mut after);
        (
            TextChange {
                old_text: text.clone(),
                changes,
            },
            after,
        )
    }

    /// Takes a side through the model the way the view does.
    fn take(model: &mut MergeModel, text: &Rope, index: usize, side: Side) -> Rope {
        let (range, insert, lines) = model.take_edit(index, side, text).expect("pending");
        let (change, after) = edit(text, range.start, range.end, &insert);
        model.follow(&[change], &after);
        model.applied(index, side, lines);
        after
    }

    fn conflict() -> MergeModel {
        MergeModel::new("a\nb\nc\n", "a\nX\nc\n", "a\nY\nc\n")
    }

    #[test]
    fn taking_both_sides_puts_the_second_after_the_first() {
        let mut model = conflict();
        assert_eq!(model.initial, "a\nb\nc\n");
        assert_eq!(model.unresolved(), 1);
        let text = Rope::from_str(&model.initial);
        let text = take(&mut model, &text, 0, Side::Left);
        assert_eq!(text.to_string(), "a\nX\nc\n");
        assert_eq!(model.blocks[0].result, 1..2);
        assert!(model.blocks[0].pending());
        let text = take(&mut model, &text, 0, Side::Right);
        assert_eq!(text.to_string(), "a\nX\nY\nc\n");
        assert_eq!(model.blocks[0].result, 1..3);
        assert_eq!(model.blocks[0].order, [Side::Left, Side::Right]);
        assert_eq!(model.unresolved(), 0);
        assert!(model.take_edit(0, Side::Left, &text).is_none());
    }

    #[test]
    fn ignoring_a_side_resolves_with_the_other() {
        let mut model = conflict();
        let text = Rope::from_str(&model.initial);
        model.ignore(0, Side::Left);
        assert_eq!(model.unresolved(), 1);
        let text = take(&mut model, &text, 0, Side::Right);
        assert_eq!(text.to_string(), "a\nY\nc\n");
        assert_eq!(model.unresolved(), 0);
        // Ignoring both leaves the base.
        let mut model = conflict();
        model.ignore(0, Side::Left);
        model.ignore(0, Side::Right);
        assert_eq!(model.unresolved(), 0);
    }

    #[test]
    fn blocks_follow_the_lines_while_the_result_is_edited() {
        let mut model = MergeModel::new("a\nb\nc\nd\n", "a\nb\nX\nd\n", "a\nb\nY\nd\n");
        let text = Rope::from_str(&model.initial);
        assert_eq!(model.blocks[0].result, 2..3);
        // A line typed above moves the block down.
        let (change, text) = edit(&text, 0, 0, "new\n");
        model.follow_edits(&[change], &text);
        assert_eq!(model.blocks[0].result, 3..4);
        // A line typed at the start of the next line stays out of it.
        let start = text.line_to_char(4);
        let (change, text) = edit(&text, start, start, "after\n");
        model.follow_edits(&[change], &text);
        assert_eq!(model.blocks[0].result, 3..4);
        // A line break typed inside the block makes it longer.
        let inside = text.line_to_char(3) + 1;
        let (change, text) = edit(&text, inside, inside, "\n");
        model.follow_edits(&[change], &text);
        assert_eq!(model.blocks[0].result, 3..5);
        assert_eq!(model.blocks[0].tone(), Tone::Done);
    }

    #[test]
    fn undo_and_redo_of_a_taken_side_are_recognized() {
        let mut model = conflict();
        let base = Rope::from_str(&model.initial);
        let taken = take(&mut model, &base, 0, Side::Left);
        assert_eq!(model.blocks[0].left, Take::Applied);
        // Undo: the block's text is the base again — the side is pending.
        let start = taken.line_to_char(1);
        let end = taken.line_to_char(2);
        let (change, undone) = edit(&taken, start, end, "b\n");
        model.follow_edits(&[change], &undone);
        assert_eq!(model.blocks[0].left, Take::Pending);
        assert!(model.blocks[0].order.is_empty());
        assert_eq!(model.blocks[0].result, 1..2);
        // Redo: the left side's text again.
        let start = undone.line_to_char(1);
        let end = undone.line_to_char(2);
        let (change, redone) = edit(&undone, start, end, "X\n");
        model.follow_edits(&[change], &redone);
        assert_eq!(model.blocks[0].left, Take::Applied);
        // Typing something else is a decision of its own.
        let at = redone.line_to_char(1);
        let (change, typed) = edit(&redone, at, at, "// ");
        model.follow_edits(&[change], &typed);
        assert_eq!(model.blocks[0].left, Take::Applied);
        assert!(model.blocks[0].edited && !model.blocks[0].pending());
        // Undone, the other side waits again.
        let (change, back) = edit(&typed, at, at + 3, "");
        model.follow_edits(&[change], &back);
        assert!(model.blocks[0].offers(Side::Right));
    }

    #[test]
    fn an_empty_conflict_takes_what_is_typed_at_its_place() {
        // Both sides added different lines at the end: the base has none there.
        let mut model = MergeModel::new("a\n", "a\nours\n", "a\ntheirs\n");
        assert_eq!(model.blocks[0].result, 1..1);
        let text = Rope::from_str(&model.initial);
        let (change, text) = edit(&text, 2, 2, "mine\n");
        model.follow_edits(&[change], &text);
        assert_eq!(model.blocks[0].result, 1..2);
    }

    #[test]
    fn a_side_without_a_final_line_break_is_joined_on_a_line_of_its_own() {
        let mut model = MergeModel::new("a\nb", "a\nX", "a\nY");
        let text = Rope::from_str(&model.initial);
        let text = take(&mut model, &text, 0, Side::Left);
        assert_eq!(text.to_string(), "a\nX");
        let text = take(&mut model, &text, 0, Side::Right);
        assert_eq!(text.to_string(), "a\nX\nY");
        assert_eq!(model.blocks[0].result, 1..3);
    }

    #[test]
    fn a_cursor_finds_its_block_on_each_pane() {
        let model = MergeModel::new("a\nb\nc\n", "a\nX\nX2\nc\n", "a\nc\n");
        assert_eq!(model.block_at(Pane::Left, 2), Some(0));
        assert_eq!(model.block_at(Pane::Result, 1), Some(0));
        // Theirs deleted the line: the empty block is before line 1.
        assert_eq!(model.block_at(Pane::Right, 1), Some(0));
        assert_eq!(model.block_at(Pane::Left, 3), None);
    }

    /// A conflict, then a change of theirs, then one of ours.
    fn mixed() -> MergeModel {
        MergeModel::new(
            "a\nb\nc\nd\ne\nf\ng\n",
            "a\nX\nc\nd\ne\nF\ng\n",
            "a\nY\nc\nD\ne\nf\ng\n",
        )
    }

    #[test]
    fn changes_of_one_side_wait_for_a_decision_too() {
        let mut model = mixed();
        assert_eq!(model.initial, "a\nb\nc\nd\ne\nf\ng\n");
        assert_eq!(model.progress(), Progress::Conflicts(1));
        let text = Rope::from_str(&model.initial);
        assert!(!model.touched(&text));
        assert!(model.blocks[1].offers(Side::Right) && !model.blocks[1].offers(Side::Left));
        let text = take(&mut model, &text, 0, Side::Left);
        model.ignore(0, Side::Right);
        assert_eq!(model.progress(), Progress::Changes(2));
        assert!(model.touched(&text));
        let text = take(&mut model, &text, 1, Side::Right);
        // Left out, the change leaves the base.
        model.ignore(2, Side::Left);
        assert_eq!(model.progress(), Progress::Done);
        assert_eq!(text.to_string(), "a\nX\nc\nD\ne\nf\ng\n");
        // The same change of both sides is in from the start.
        let same = MergeModel::new("a\nb\n", "a\nX\n", "a\nX\n");
        assert_eq!(
            (same.progress(), same.initial.as_str()),
            (Progress::Done, "a\nX\n")
        );
    }

    #[test]
    fn the_steps_go_around_what_waits() {
        let mut model = mixed();
        let on = |index| Spot { index, on: true };
        let before = |index| Spot { index, on: false };
        assert_eq!(model.first_stop(), Some(0));
        assert_eq!(model.step(on(0), true), Some(1));
        assert_eq!(model.step(before(1), true), Some(1));
        assert_eq!(model.step(on(2), true), Some(0));
        assert_eq!(model.step(on(0), false), Some(2));
        assert_eq!(model.step(before(1), false), Some(0));
        model.ignore(1, Side::Right);
        assert_eq!(model.step(on(0), true), Some(2));
        // The conflict first, wherever it is.
        let model = MergeModel::new("a\nb\nc\n", "A\nb\nX\n", "a\nb\nY\n");
        assert_eq!(model.first_stop(), Some(1));
        assert_eq!(model.spot(Pane::Result, 1), before(1));
        assert_eq!(model.spot(Pane::Result, 2), on(1));
    }

    #[test]
    fn a_whole_side_goes_in_around_what_was_typed() {
        for (side, whole) in [
            (Side::Left, "new\na\nX\nc\nd\ne\nF\ng\n"),
            (Side::Right, "new\na\nY\nc\nD\ne\nf\ng\n"),
        ] {
            let mut model = mixed();
            let text = Rope::from_str(&model.initial);
            let (change, text) = edit(&text, 0, 0, "new\n");
            model.follow_edits(&[change], &text);
            let edits = model.take_all_edits(side, &text);
            let changes = edits
                .into_iter()
                .map(|(range, text)| (range.start, range.end, Some(text)));
            let changes = ChangeSet::from_changes(text.len_chars(), changes);
            let mut after = text.clone();
            changes.apply(&mut after);
            model.applied_all(side);
            assert_eq!(after.to_string(), whole);
            assert_eq!(model.progress(), Progress::Done);
            let block = &model.blocks[1];
            assert_eq!(
                block_text(&after, &block.result),
                model.side_text(block, side)
            );
        }
    }
}
