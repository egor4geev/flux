//! Deciding the blocks: a side taken or left out, all of a side, the simple ones, text typed into the result.

use std::ops::Range;

use flux_core::{Rope, TextChange};
use flux_git_store::GitEvent;
use gpui::{App, Context, Entity};

use crate::Editor;
use crate::model::merge::{Side, Take, char_of_line, line_count, simple_merge};
use crate::ui::merge::{MergeView, Panes, State, wake_after_hold};
use flux_base::i18n::{tr, trn};

/// Edits the result as one undoable step, the view staying where it is; what changed, and the text after it.
fn edit(
    result: &Entity<Editor>,
    edits: Vec<(Range<usize>, String)>,
    cx: &mut App,
) -> (Vec<TextChange>, Rope) {
    result.update(cx, |editor, cx| {
        editor.replace_ranges(edits, cx);
        editor.autoscroll = None;
        (taken_changes(editor), editor.document.text().clone())
    })
}

/// The edits recorded since they were last taken.
fn taken_changes(editor: &mut Editor) -> Vec<TextChange> {
    editor
        .recorded_changes
        .as_mut()
        .map(std::mem::take)
        .unwrap_or_default()
}

impl Panes {
    /// Takes a side of a block into the result. `Some(true)` — the lines flash.
    fn take(&mut self, index: usize, side: Side, cx: &mut App) -> Option<bool> {
        let text = self.result.read(cx).document.text().clone();
        let (range, insert, lines) = self.model.take_edit(index, side, &text)?;
        let was = self.model.blocks[index].clone();
        // The side's lines end the block: the whole of it, or after the side taken first.
        let brought = line_count(self.model.side_text(&was, side));
        let new_lines = lines.end.saturating_sub(brought).max(lines.start)..lines.end;
        let (changes, text) = edit(&self.result, vec![(range, insert)], cx);
        // The other blocks move with the edit; this one is exactly the taken text.
        self.model.follow(&changes, &text);
        self.model.applied(index, side, lines);
        Some(self.flash(index, was, new_lines))
    }

    /// Merges the sides of a conflict that changed different words. `Some(true)` — the lines flash.
    fn merge_words(&mut self, index: usize, cx: &mut App) -> Option<bool> {
        let block = &self.model.blocks[index];
        if !block.offers(Side::Left) || !block.offers(Side::Right) {
            return None;
        }
        let merged = simple_merge(
            self.model.base_text(block),
            self.model.side_text(block, Side::Left),
            self.model.side_text(block, Side::Right),
        )?;
        let text = self.result.read(cx).document.text();
        let range = char_of_line(text, block.result.start)..char_of_line(text, block.result.end);
        let lines = block.result.start..block.result.start + line_count(&merged);
        let was = block.clone();
        let (changes, text) = edit(&self.result, vec![(range, merged.clone())], cx);
        self.model.follow(&changes, &text);
        self.model.merged(index, merged, lines.clone());
        Some(self.flash(index, was, lines))
    }
}

impl MergeView {
    /// The user edited the result: the blocks follow.
    pub(in crate::ui::merge) fn result_edited(&mut self, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let (changes, text) = panes.result.update(cx, |editor, _| {
            (taken_changes(editor), editor.document.text().clone())
        });
        if !changes.is_empty() {
            panes.model.follow_edits(&changes, &text);
            // Typing, undo: the lines a decision brought may be anywhere now.
            panes.flashes.clear();
        }
        cx.notify();
    }

    /// The arrow of a side: its lines go into the result.
    pub(in crate::ui::merge) fn take(&mut self, index: usize, side: Side, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        if panes.take(index, side, cx) == Some(true) {
            wake_after_hold(cx);
        }
        self.stand_on(index, cx);
    }

    /// The cross of a side: it is left out.
    pub(in crate::ui::merge) fn leave_out(
        &mut self,
        index: usize,
        side: Side,
        cx: &mut Context<Self>,
    ) {
        if let State::Ready(panes) = &mut self.state
            && let Some(was) = panes.model.blocks.get(index).cloned()
        {
            panes.model.ignore(index, side);
            if panes.model.blocks[index] != was {
                panes.flash(index, was, 0..0);
            }
        }
        self.stand_on(index, cx);
    }

    /// ⌃⌘→ / ⌃⌘←: the side of the current block; once more, and the other side is left out. A block that is decided
    /// gives way to the next one, as F7 would.
    pub(in crate::ui::merge) fn take_current(&mut self, side: Side, cx: &mut Context<Self>) {
        let State::Ready(panes) = &self.state else {
            return;
        };
        let Some(index) = panes.current() else {
            return self.step(true, cx);
        };
        let block = &panes.model.blocks[index];
        if block.offers(side) {
            self.take(index, side, cx);
        } else if block.take(side) == Take::Applied && block.offers(side.other()) {
            self.leave_out(index, side.other(), cx);
        }
        if let State::Ready(panes) = &self.state
            && !panes.model.blocks[index].pending()
            && panes.model.unresolved() > 0
        {
            self.step(true, cx);
        }
    }

    /// "Accept Left" / "Accept Right": every block as it is on that side, in one undoable edit.
    pub(in crate::ui::merge) fn take_all(&mut self, side: Side, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let text = panes.result.read(cx).document.text().clone();
        let edits = panes.model.take_all_edits(side, &text);
        let was = panes.model.blocks.clone();
        if !edits.is_empty() {
            edit(&panes.result, edits, cx);
        }
        panes.model.applied_all(side);
        for (index, was) in was.into_iter().enumerate() {
            if panes.model.blocks[index] != was {
                panes.flash(index, was, 0..0);
            }
        }
        panes.forget_carets(cx);
        cx.notify();
    }

    /// What needs no thought: the changes of one side are taken, conflicts of different words are merged.
    pub(in crate::ui::merge) fn resolve_simple(&mut self, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let mut done = 0;
        let mut flashed = false;
        for index in 0..panes.model.blocks.len() {
            let block = &panes.model.blocks[index];
            let side = [Side::Left, Side::Right]
                .into_iter()
                .find(|side| !block.is_conflict() && block.offers(*side));
            let resolved = match side {
                Some(side) => panes.take(index, side, cx),
                None if block.is_conflict() => panes.merge_words(index, cx),
                None => None,
            };
            done += usize::from(resolved.is_some());
            flashed |= resolved == Some(true);
        }
        if flashed {
            wake_after_hold(cx);
        }
        panes.forget_carets(cx);
        let message = match done {
            0 => tr("No simple conflicts: each one needs a decision").to_string(),
            done => trn(done, "{n} change resolved", "{n} changes resolved"),
        };
        self.git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
        cx.notify();
    }

    /// Whether "Resolve Simple" has something to do.
    pub(in crate::ui::merge) fn has_simple(&self) -> bool {
        let State::Ready(panes) = &self.state else {
            return false;
        };
        let model = &panes.model;
        model.blocks.iter().any(|block| {
            let offers = |side| block.offers(side);
            match block.is_conflict() {
                false => block.pending(),
                true => {
                    offers(Side::Left)
                        && offers(Side::Right)
                        && simple_merge(
                            model.base_text(block),
                            model.side_text(block, Side::Left),
                            model.side_text(block, Side::Right),
                        )
                        .is_some()
                }
            }
        })
    }
}
