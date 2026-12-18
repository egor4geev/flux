use std::collections::BTreeSet;
use std::ops::Range;

use flux_core::{Assoc, Rope, TextChange};

use crate::editor::ui::merge::{
    Block, MergeModel, Pane, Side, Take, block_text, char_of_line, end_line, join, line_count,
    line_ranges, start_line, touches,
};

impl MergeModel {
    pub fn new(base: &str, ours: &str, theirs: &str) -> Self {
        let chunks = flux_git::merge3(base, ours, theirs);
        let (initial, ranges) = flux_git::initial_result(base, ours, theirs, &chunks);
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

    /// How many conflicts still need a decision.
    pub fn unresolved(&self) -> usize {
        self.blocks.iter().filter(|block| block.pending()).count()
    }

    pub fn conflicts(&self) -> usize {
        self.blocks
            .iter()
            .filter(|block| block.is_conflict())
            .count()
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
        if block.take(side) != Take::Pending {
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
            Some((start..end, text.to_string(), lines))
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

    /// The magic wand merged the block: its text is `merged` (in the result already).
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
    pub(in crate::editor::ui::merge) fn follow(
        &mut self,
        changes: &[TextChange],
        text: &Rope,
    ) -> BTreeSet<usize> {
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
        if !block.is_conflict() {
            return;
        }
        let current = block_text(text, &block.result);
        let now = match &block.merged {
            Some(merged) => merged.clone(),
            None => self.expected(block, &block.order),
        };
        if current == now {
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
            .find(|order| self.expected(block, order) == current)
            .map(|order| order.to_vec());
        let Some(order) = found else {
            return;
        };
        let block = &mut self.blocks[index];
        for side in [Side::Left, Side::Right] {
            let take = if order.contains(&side) {
                Take::Applied
            } else if block.take(side) == Take::Ignored {
                Take::Ignored
            } else {
                Take::Pending
            };
            block.set_take(side, take);
        }
        block.order = order;
        block.merged = None;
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

    /// Line pairs to scroll a side along the result: `old` — the result's lines, `new` — the side's.
    pub(in crate::editor::ui::merge) fn hunks(&self, side: Side) -> Vec<flux_git::Hunk> {
        self.blocks
            .iter()
            .map(|block| flux_git::Hunk {
                old: block.result.clone(),
                new: block.lines(side).clone(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(model.blocks[0].pending());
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
        // Typing something else keeps the decision.
        let at = redone.line_to_char(1);
        let (change, typed) = edit(&redone, at, at, "// ");
        model.follow_edits(&[change], &typed);
        assert_eq!(model.blocks[0].left, Take::Applied);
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
}
