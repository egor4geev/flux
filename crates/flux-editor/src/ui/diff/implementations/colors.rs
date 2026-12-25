//! The colors of the blocks: what the old text had in red, what the new one has in green, the
//! changed words stronger.

use std::ops::Range;
use std::rc::Rc;

use gpui::{Context, Entity, Hsla, Window};

use crate::Editor;
use crate::model::diff::{DiffModel, word_ranges};
use crate::ui::diff::{Decorations, DiffView};
use flux_base::motion;
use flux_base::theme::Theme;

fn lines(range: &Range<u32>) -> Range<usize> {
    range.start as usize..range.end as usize
}

/// `color` faded out by `t` (0 → 1): its alpha going to nothing.
fn faded(color: Hsla, t: f32) -> Hsla {
    motion::mix(color, Hsla::transparent_black(), t)
}

impl DiffView {
    /// The block of `model` a revert's fade draws instead (the diff hasn't come back yet).
    pub(in crate::ui::diff) fn reverted_index(&self, model: &Rc<DiffModel>) -> Option<usize> {
        self.reverted
            .as_ref()
            .filter(|reverted| Rc::ptr_eq(&reverted.model, model))
            .map(|reverted| reverted.index)
    }

    /// The blocks the commit leaves out, index-aligned with the model's.
    pub(in crate::ui::diff) fn left_out(&self, model: &DiffModel, cx: &Context<Self>) -> Vec<bool> {
        if !self.has_checkboxes(cx) {
            return Vec::new();
        }
        let git = self.git.read(cx);
        let included = |hunk| git.is_hunk_included(&self.key, hunk);
        model.hunks.iter().map(|hunk| !included(hunk)).collect()
    }

    /// Hands both sides their colors for this frame.
    pub(in crate::ui::diff) fn decorate_sides(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(model) = &self.model else {
            return;
        };
        let ui = Theme::ui(cx);
        let text = |editor: &Option<Entity<Editor>>| {
            let editor = editor.as_ref()?;
            Some(editor.read(cx).document.text().clone())
        };
        let (left_text, right_text) = (text(&self.base_editor), text(&self.working));
        let left_out = self.left_out(model, cx);
        let replaced = self.reverted_index(model);
        let (mut left, mut right) = (Decorations::default(), Decorations::default());
        for (index, (hunk, words)) in self.rows.hunks.iter().zip(&model.words).enumerate() {
            if replaced == Some(index) {
                continue;
            }
            let (old, new) = (lines(&hunk.old), lines(&hunk.new));
            if !old.is_empty() {
                left.lines.push((old.clone(), ui.diff_deleted_bg));
                left.marks.push((old.clone(), ui.diff_deleted));
            }
            // The only scrollbar is on the right: lines that are gone are marked where they were.
            let mark = match new.is_empty() {
                true => ui.diff_deleted,
                false => ui.diff_added,
            };
            right.marks.push((new.clone(), mark));
            if !new.is_empty() {
                right.lines.push((new.clone(), ui.diff_added_bg));
            }
            if let Some(text) = &left_text {
                let color = ui.diff_deleted_word;
                let words = word_ranges(text, hunk.old.start, &words.old, color);
                left.words.extend(words);
            }
            if let Some(text) = &right_text {
                let color = ui.diff_added_word;
                let words = word_ranges(text, hunk.new.start, &words.new, color);
                right.words.extend(words);
            }
            if left_out.get(index) == Some(&true) {
                left.quiet.push(old.clone());
                right.quiet.push(new.clone());
            }
            if index == self.current {
                left.numbers = Some((old, ui.accent_text));
                right.numbers = Some((new, ui.accent_text));
            }
        }
        // A block just reverted fades out where it was, on the lines that are there now.
        if let Some(reverted) = &self.reverted {
            let t = motion::animate(reverted.since, motion::FADE, window);
            left.lines
                .push((lines(&reverted.old), faded(ui.diff_deleted_bg, t)));
            right
                .lines
                .push((lines(&reverted.new), faded(ui.diff_added_bg, t)));
        }
        self.decorate(&self.base_editor, left, cx);
        self.decorate(&self.working, right, cx);
    }

    /// Hands the unified text its colors; its gutter draws its own.
    pub(in crate::ui::diff) fn decorate_unified(&self, cx: &mut Context<Self>) {
        let (Some(editor), Some((model, unified))) = (&self.unified_editor, &self.unified_text)
        else {
            return;
        };
        let ui = Theme::ui(cx);
        let text = editor.read(cx).document.text().clone();
        let left_out = self.left_out(model, cx);
        let mut decorations = Decorations::default();
        for (index, start) in unified.hunk_starts.iter().enumerate() {
            let (hunk, words) = (&model.hunks[index], &model.words[index]);
            let old = *start..*start + hunk.old.len();
            let new = old.end..old.end + hunk.new.len();
            for (lines, background, line) in [
                (old.clone(), ui.diff_deleted_bg, ui.diff_deleted),
                (new.clone(), ui.diff_added_bg, ui.diff_added),
            ] {
                if !lines.is_empty() {
                    decorations.lines.push((lines.clone(), background));
                    decorations.marks.push((lines, line));
                }
            }
            for (first, words, color) in [
                (old.start, &words.old, ui.diff_deleted_word),
                (new.start, &words.new, ui.diff_added_word),
            ] {
                let words = word_ranges(&text, first as u32, words, color);
                decorations.words.extend(words);
            }
            if left_out.get(index) == Some(&true) {
                decorations.quiet.push(old.start..new.end);
            }
        }
        self.decorate(&self.unified_editor, decorations, cx);
    }

    fn decorate(
        &self,
        editor: &Option<Entity<Editor>>,
        decorations: Decorations,
        cx: &mut Context<Self>,
    ) {
        let host = Some(cx.entity_id());
        if let Some(editor) = editor {
            editor.update(cx, |editor, _| {
                editor.in_view(host, |editor| {
                    editor.frame_decorations = Some(Rc::new(decorations))
                })
            });
        }
    }
}
