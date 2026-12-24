//! The rows of a frame: what is folded, what keeps the sides level, and the side that leads.

use std::rc::Rc;

use flux_git::Hunk;
use gpui::prelude::*;
use gpui::{App, Background, Context, Entity, Point, Window, canvas, pattern_slash, point};

use crate::Editor;
use crate::model::diff::{
    DiffModel, Fold, Rows, Side, Spot, around, folds, level, moved, open, reverted, still_folded,
    unified_folds,
};
use crate::ui::diff::{DiffView, cursor_line};
use crate::wrap::{Anchor, Gap};
use flux_base::theme::{self, Theme, UiColors};

/// Where a side has no lines of a block: a hatch, its lines a pixel wide and this far apart.
const HATCH: f32 = 5.;

pub(in crate::ui::diff) fn hatch(ui: &UiColors, window: &Window) -> Background {
    // The pattern counts the pixels of the screen along a side of the area, not across the lines.
    let across = window.scale_factor() * std::f32::consts::SQRT_2;
    let color = UiColors::tint(ui.foreground, 0.05);
    pattern_slash(color, across, HATCH * across)
}

impl DiffView {
    /// Lays out the rows of this frame before the texts are drawn: the blocks as they are now, the
    /// folds, the empty rows. What is at the top stays there.
    pub(in crate::ui::diff) fn lay_rows(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(model) = self.model.clone() else {
            return;
        };
        let hunks = self.live_hunks(&model, cx);
        self.current = self.current.min(hunks.len().saturating_sub(1));
        let folds = self.live_folds(&model, &hunks, window, cx);
        let ui = Theme::ui(cx);
        let bar = Some(ui.hover.into());
        let top = self.top.take();
        if self.unified {
            let (Some(editor), Some((_, unified))) = (&self.unified_editor, &self.unified_text)
            else {
                return;
            };
            let gaps = unified_folds(&hunks, &folds, bar);
            let lines: Vec<usize> = gaps.iter().map(|gap| gap.line).collect();
            self.space(editor, gaps, top.map(|line| unified.line_of_new(line)), cx);
            let wrap = &editor.read(cx).wrap;
            let row = |line: &usize| wrap.line_to_row(*line);
            self.rows = Rc::new(Rows {
                tops: unified.hunk_starts.iter().map(row).collect(),
                folds: folds.into_iter().zip(lines.iter().map(row)).collect(),
                hunks,
            });
            return;
        }
        self.choose_driver(cx);
        let new_lines = self.new_lines(&model, cx);
        let missing = Some(hatch(&ui, window));
        let (left, right) = match (&self.base_editor, &self.working) {
            (Some(_), Some(_)) => level(&hunks, &folds, model.old_lines, new_lines, missing, bar),
            // One text alone has nothing to keep level with.
            _ => (Vec::new(), Vec::new()),
        };
        let leads = |side: Side| {
            top.filter(|_| self.driver == side)
                .map(|line| line as usize)
        };
        if let Some(editor) = &self.base_editor {
            self.space(editor, left, leads(Side::Left), cx);
        }
        if let Some(editor) = &self.working {
            self.space(editor, right, leads(Side::Right), cx);
        }
        self.reach_alike(cx);
        self.rows = Rc::new(self.place_rows(hunks, folds, cx));
    }

    /// The blocks over the texts as they are now: the diff may be behind a revert or an edit.
    fn live_hunks(&self, model: &Rc<DiffModel>, cx: &App) -> Vec<Hunk> {
        if self.unified {
            return model.hunks.clone();
        }
        if let Some(just) = &self.reverted
            && Rc::ptr_eq(&just.model, model)
        {
            return reverted(&model.hunks, just.index, just.new.clone());
        }
        let more = i64::from(self.new_lines(model, cx)) - i64::from(model.new_lines);
        match &self.working {
            Some(editor) if more != 0 => moved(&model.hunks, cursor_line(editor, cx) as u32, more),
            _ => model.hunks.clone(),
        }
    }

    /// How many lines the right side has now.
    fn new_lines(&self, model: &DiffModel, cx: &App) -> u32 {
        match &self.working {
            Some(editor) if !self.unified => editor.read(cx).document.text().len_lines() as u32,
            _ => model.new_lines,
        }
    }

    /// What stays folded. The caret makes the block it is in the current one, and opens the lines
    /// around it where it went into a fold.
    fn live_folds(
        &mut self,
        model: &DiffModel,
        hunks: &[Hunk],
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<Fold> {
        let all = folds(hunks, model.old_lines, self.new_lines(model, cx));
        self.see_caret(window, cx);
        match self.caret_spot(hunks, window, cx) {
            Some(Spot::Block(index)) => self.current = index,
            Some(Spot::Same { old, .. })
                if all.iter().any(|fold| fold.old.contains(&old))
                    && !self.opened.iter().any(|lines| lines.contains(&old)) =>
            {
                open(&mut self.opened, around(old..old + 1));
            }
            _ => {}
        }
        still_folded(all, &self.opened)
    }

    /// Gives `editor` the gaps of its text in this view. The line at the top stays there, unless
    /// another one is to go there: `top`.
    fn space(
        &self,
        editor: &Entity<Editor>,
        gaps: Vec<Gap>,
        top: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let host = Some(cx.entity_id());
        editor.update(cx, |editor, _| {
            editor.in_view(host, |editor| {
                let anchor = Anchor::of(&editor.wrap, editor.scroll.y);
                let changed = editor.wrap.set_gaps(gaps.into());
                if let Some(line) = top {
                    let row = editor.wrap.line_to_row(line);
                    editor.rest_at(point(0., row as f32 * theme::line_height()));
                } else if changed {
                    editor.scroll.y = anchor.offset(&editor.wrap);
                }
            })
        });
    }

    fn place_rows(&self, hunks: Vec<Hunk>, folds: Vec<Fold>, cx: &mut Context<Self>) -> Rows {
        let host = Some(cx.entity_id());
        let row_of = |editor: &Option<Entity<Editor>>, line: u32, cx: &mut Context<Self>| {
            let editor = editor.as_ref()?;
            Some(editor.update(cx, |editor, _| {
                editor.in_view(host, |editor| editor.wrap.line_to_row(line as usize))
            }))
        };
        // A side that has none of a block's lines has its empty rows there: the other one knows.
        let tops = hunks
            .iter()
            .map(|hunk| match hunk.new.is_empty() {
                true => row_of(&self.base_editor, hunk.old.start, cx),
                false => row_of(&self.working, hunk.new.start, cx),
            })
            .map(Option::unwrap_or_default)
            .collect();
        let folds = folds
            .into_iter()
            .map(|fold| {
                let row = row_of(&self.working, fold.new.start, cx).unwrap_or_default();
                (fold, row)
            })
            .collect();
        Rows { hunks, tops, folds }
    }

    /// The side that moved since the last frame, or is about to, leads; of both, the one that led.
    fn choose_driver(&mut self, cx: &Context<Self>) {
        let host = Some(cx.entity_id());
        self.driver = match (&self.base_editor, &self.working, self.synced) {
            (Some(left), Some(right), Some((left_was, right_was))) => {
                let left = left.read(cx).leaves(host, left_was);
                match (left, right.read(cx).leaves(host, right_was)) {
                    (true, false) => Side::Left,
                    (false, true) => Side::Right,
                    _ => self.driver,
                }
            }
            (Some(_), None, _) => Side::Left,
            _ => Side::Right,
        };
    }

    /// Sideways, each side goes as far as the longer line of both: they scroll together.
    fn reach_alike(&self, cx: &mut Context<Self>) {
        let (Some(left), Some(right)) = (&self.base_editor, &self.working) else {
            return;
        };
        let host = Some(cx.entity_id());
        let width = |editor: &Entity<Editor>, cx: &mut Context<Self>| {
            editor.update(cx, |editor, _| {
                editor.in_view(host, |editor| {
                    editor.layout.as_ref().map_or(0., |layout| layout.widest())
                })
            })
        };
        let (left_width, right_width) = (width(left, cx), width(right, cx));
        for (editor, other) in [(left, right_width), (right, left_width)] {
            editor.update(cx, |editor, _| {
                editor.in_view(host, |editor| editor.reach = other)
            });
        }
    }

    /// Between the leading side and the other one, in the order they are laid out: the second goes
    /// where the first one is now.
    pub(in crate::ui::diff) fn render_link(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let (left, right) = (self.base_editor.clone()?, self.working.clone()?);
        let (leader, follower) = match self.driver {
            Side::Left => (left, right),
            Side::Right => (right, left),
        };
        let host = Some(cx.entity_id());
        let link = canvas(
            move |_, _, cx| {
                let scroll = leader.read(cx).scroll_in(host);
                follower.update(cx, |editor, _| {
                    editor.in_view(host, |editor| editor.rest_at(scroll))
                });
            },
            |_, _, _, _| {},
        );
        Some(link.absolute().size_0())
    }

    /// Where the texts are scrolled in this frame, once they are laid out.
    pub(in crate::ui::diff) fn settled(&mut self, cx: &Context<Self>) -> Point<f32> {
        let host = Some(cx.entity_id());
        let scroll = |editor: &Option<Entity<Editor>>| {
            let editor = editor.as_ref()?;
            Some(editor.read(cx).scroll_in(host))
        };
        if self.unified {
            return scroll(&self.unified_editor).unwrap_or_default();
        }
        let (left, right) = (scroll(&self.base_editor), scroll(&self.working));
        if let (Some(left), Some(right)) = (left, right) {
            self.synced = Some((left, right));
        }
        right.or(left).unwrap_or_default()
    }
}
