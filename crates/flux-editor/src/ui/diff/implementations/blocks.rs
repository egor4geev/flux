//! What a block's buttons do: its old lines go back, the commit takes it or leaves it out.

use std::time::Instant;

use flux_git::FileStatus;
use gpui::{App, Context, Window};

use crate::api::DiffViewEvent;
use crate::model::diff::{
    Reverted, Spot, around, block, char_of_line, line_ranges, normalize, open,
};
use crate::ui::diff::DiffView;
use flux_base::motion;
use flux_base::theme;

impl DiffView {
    /// Whether the blocks get a button that takes them back: the right side is the working copy, or
    /// a proposal (it rejects that change).
    pub(in crate::ui::diff) fn can_revert(&self) -> bool {
        match self.is_proposal() {
            true => self.working.is_some(),
            false => self.working_copy().is_some(),
        }
    }

    /// Whether the blocks have buttons at all.
    pub(in crate::ui::diff) fn has_buttons(&self, cx: &App) -> bool {
        self.can_revert() || self.can_roll_back(cx) || self.has_checkboxes(cx)
    }

    /// Whether the whole file can go back to HEAD: it is a change of the working tree.
    pub(in crate::ui::diff) fn can_roll_back(&self, cx: &App) -> bool {
        self.compare.is_none()
            && self.proposal.is_none()
            && self
                .git
                .read(cx)
                .status_of(&self.key)
                .is_some_and(|status| status != FileStatus::Conflicted)
    }

    /// ⌥⌘Z: the whole file goes back to HEAD, after a question.
    pub(in crate::ui::diff) fn roll_back_file(&mut self, cx: &mut Context<Self>) {
        if self.can_roll_back(cx) {
            cx.emit(DiffViewEvent::RollBack);
        }
    }

    /// A block's HEAD lines replace its working copy lines (one undo step).
    pub(in crate::ui::diff) fn revert(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.can_revert() {
            return;
        }
        let (Some(model), Some(working)) = (self.fresh_model(), self.working.clone()) else {
            return;
        };
        let Some(hunk) = model.hunks.get(index).cloned() else {
            return;
        };
        let old = block(&model.base, &line_ranges(&model.base), &hunk.old).to_string();
        let reverted = working.update(cx, |editor, cx| {
            let text = editor.document.text();
            // The model must be of this text: a block of a stale diff would land elsewhere.
            if *normalize(&text.to_string()) != *model.text {
                return None;
            }
            let start = char_of_line(text, hunk.new.start as usize);
            let end = char_of_line(text, hunk.new.end as usize);
            let old = match editor.document.line_ending() {
                "\r\n" => old.replace('\n', "\r\n"),
                _ => old,
            };
            editor.replace_ranges(vec![(start..end, old)], cx);
            Some(editor.document.text().clone())
        });
        let Some(text) = reverted else {
            return;
        };
        self.edited = true;
        // Its lines don't fold away under the mouse.
        open(&mut self.opened, around(hunk.old.clone()));
        // The block fades out where it is rather than snapping off when the diff comes back.
        if motion::enabled() {
            let lines = hunk.old.len() as u32;
            self.reverted = Some(Reverted {
                model,
                index,
                old: hunk.old.clone(),
                new: hunk.new.start..hunk.new.start + lines,
                text,
                since: Instant::now(),
            });
        }
        cx.notify();
    }

    /// ⌃⌘→: takes back the block the caret is in, or the current one while it is in sight.
    pub(in crate::ui::diff) fn revert_current(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.rows.clone();
        let index = match self.caret_spot(&rows.hunks, window, cx) {
            Some(Spot::Block(index)) => index,
            _ => self.current,
        };
        if let Some(block) = rows.blocks.get(index)
            && self.in_sight(block.clone(), cx)
        {
            self.revert(index, cx);
        }
    }

    /// Whether some of `rows` were on screen in the last frame.
    fn in_sight(&self, rows: std::ops::Range<usize>, cx: &mut Context<Self>) -> bool {
        let host = Some(cx.entity_id());
        let Some(editor) = self.texts().pop() else {
            return false;
        };
        let lh = theme::line_height();
        let (top, height) = editor.update(cx, |editor, _| {
            editor.in_view(host, |editor| {
                let height = editor
                    .layout
                    .as_ref()
                    .map_or(0., |layout| f32::from(layout.text_bounds.size.height));
                (editor.scroll.y, height)
            })
        });
        rows.end as f32 * lh > top && (rows.start as f32) * lh < top + height
    }

    /// Whether the blocks get commit checkboxes: a changed tracked file (a new or a deleted one is
    /// committed whole).
    pub(in crate::ui::diff) fn has_checkboxes(&self, cx: &App) -> bool {
        self.compare.is_none()
            && self.proposal.is_none()
            && self.working.is_some()
            && !self.new_file
            && matches!(
                self.git.read(cx).status_of(&self.key),
                Some(FileStatus::Modified | FileStatus::Renamed | FileStatus::TypeChanged)
            )
    }

    pub(in crate::ui::diff) fn toggle_hunk(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(model) = self.model.clone() else {
            return;
        };
        let Some(hunk) = model.hunks.get(index) else {
            return;
        };
        let key = self.key.clone();
        self.git.update(cx, |git, cx| {
            let included = git.is_hunk_included(&key, hunk);
            git.set_hunk_included(&key, hunk, !included, &model.hunks, cx)
        });
    }
}
