//! The rows of a frame: how the lines wrap, what is folded, what keeps the sides level, and the side
//! that leads.

use std::rc::Rc;

use flux_git::Hunk;
use gpui::prelude::*;
use gpui::{
    App, Background, Context, Entity, Pixels, Point, Size, Window, canvas, pattern_slash, point, px,
};

use crate::Editor;
use crate::element::gutter;
use crate::model::diff::{
    DiffModel, Fold, Levels, Rows, Side, Spot, around, folds, level, moved, open, reverted,
    still_folded, unified_folds,
};
use crate::ui::diff::{DiffView, LANE, MIDDLE, cursor_line};
use crate::wrap::{Anchor, Gap, WrapMap};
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
    /// What this frame shows: the blocks as they are now, and what stays folded. The rows of it are
    /// laid out by [`Self::render_rows`], once the width of the texts is known.
    pub(in crate::ui::diff) fn shown_now(
        &mut self,
        window: &Window,
        cx: &Context<Self>,
    ) -> (Vec<Hunk>, Vec<Fold>) {
        let Some(model) = self.model.clone() else {
            return (Vec::new(), Vec::new());
        };
        let hunks = self.live_hunks(&model, cx);
        self.current = self.current.min(hunks.len().saturating_sub(1));
        let folds = self.live_folds(&model, &hunks, window, cx);
        (hunks, folds)
    }

    /// The first child of the texts' row: before the texts are drawn, lays out the rows of `hunks`
    /// and `folds` at their width, and gives them their colors.
    pub(in crate::ui::diff) fn render_rows(
        &self,
        (hunks, folds): (Vec<Hunk>, Vec<Fold>),
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        let rows = canvas(
            move |bounds, window, cx| {
                view.update(cx, |view, cx| {
                    view.wrap_texts(bounds.size, window, cx);
                    view.lay_rows(hunks, folds, window, cx);
                    match view.unified {
                        true => view.decorate_unified(cx),
                        false => view.decorate_sides(window, cx),
                    }
                });
            },
            |_, _, _, _| {},
        );
        rows.absolute().top_0().left_0().size_full()
    }

    /// Wraps the lines of the texts, which share `area`: both sides as wide as the narrower one is, so
    /// that what they have alike takes as many rows on both.
    fn wrap_texts(&self, area: Size<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let host = Some(cx.entity_id());
        let em = gutter::em(window);
        let texts = self.texts();
        let area_width = match self.unified {
            // The blocks' buttons are over the text there: they get a place of their own.
            true if self.has_buttons(cx) => {
                area.width - px(self.unified_gutter_width() + LANE + MIDDLE)
            }
            true => area.width - px(self.unified_gutter_width() + LANE),
            false => (area.width - px(MIDDLE)) / 2.,
        };
        let widths = texts
            .iter()
            .map(|editor| gutter::text_width(editor.read(cx), area_width, em));
        let width = widths.fold(area_width, Pixels::min);
        let params = gutter::wrap_params(width, em, cx);
        let rows = (area.height / px(theme::line_height())).ceil() as usize + 1;
        let mut pending = false;
        for editor in texts {
            editor.update(cx, |editor, cx| {
                editor.in_view(host, |editor| {
                    editor.wrap_for_host(params, rows, window, cx);
                    pending |= editor.wrap.pending();
                })
            });
        }
        // A long text still wrapping at a new width: more of it in the next frame.
        if pending {
            window.request_animation_frame();
        }
    }

    /// Lays out the rows of this frame: the folds, the empty rows. What is at the top stays there.
    fn lay_rows(
        &mut self,
        hunks: Vec<Hunk>,
        folds: Vec<Fold>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let ui = Theme::ui(cx);
        let bar = Some(ui.hover.into());
        let top = self.top.take();
        if self.unified {
            self.lay_unified_rows(hunks, folds, bar, top, cx);
            return;
        }
        let levels = self.levels(&hunks, &folds, Some(hatch(&ui, window)), bar, cx);
        let leads = |side: Side| {
            top.filter(|_| self.driver == side)
                .map(|line| line as usize)
        };
        if let Some(editor) = &self.base_editor {
            self.space(editor, levels.left, leads(Side::Left), cx);
        }
        if let Some(editor) = &self.working {
            self.space(editor, levels.right, leads(Side::Right), cx);
        }
        self.rows = Rc::new(self.place_rows(hunks, folds, &levels.heights, cx));
    }

    fn lay_unified_rows(
        &mut self,
        hunks: Vec<Hunk>,
        folds: Vec<Fold>,
        bar: Option<Background>,
        top: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let (Some(editor), Some((_, unified))) = (&self.unified_editor, &self.unified_text) else {
            return;
        };
        let gaps = unified_folds(&hunks, &folds, bar);
        let lines: Vec<usize> = gaps.iter().map(|gap| gap.line).collect();
        self.space(editor, gaps, top.map(|line| unified.line_of_new(line)), cx);
        let host = Some(cx.entity_id());
        self.rows = Rc::new(editor.clone().update(cx, |editor, _| {
            editor.in_view(host, |editor| {
                let wrap = &editor.wrap;
                let block = |(start, hunk): (&usize, &Hunk)| {
                    let end = start + hunk.old.len() + hunk.new.len();
                    let height = wrap.row_in_text(end) - wrap.row_in_text(*start);
                    let top = wrap.line_to_row(*start);
                    top..top + height
                };
                let fold_rows = lines.iter().map(|line| wrap.line_to_row(*line));
                Rows {
                    blocks: unified.hunk_starts.iter().zip(&hunks).map(block).collect(),
                    folds: folds.into_iter().zip(fold_rows).collect(),
                    hunks,
                }
            })
        }));
    }

    /// The empty rows of both sides, whose texts are wrapped by now. One text alone has nothing to keep
    /// level with: its gaps are the other side's.
    fn levels(
        &self,
        hunks: &[Hunk],
        folds: &[Fold],
        missing: Option<Background>,
        bar: Option<Background>,
        cx: &mut Context<Self>,
    ) -> Levels {
        let ui = Theme::ui(cx);
        let left_out = match &self.model {
            Some(model) => self.left_out(model, cx),
            None => Vec::new(),
        };
        // The veil of what the commit leaves out is only over the lines.
        let color = |index: usize, side: Side| {
            let color = match side {
                Side::Left => ui.diff_deleted_bg,
                Side::Right => ui.diff_added_bg,
            };
            Some(match left_out.get(index) {
                Some(true) => color.opacity(0.5).into(),
                _ => color.into(),
            })
        };
        let host = Some(cx.entity_id());
        // The rows of a side, put aside while they are read.
        let take = |editor: &Option<Entity<Editor>>, cx: &mut Context<Self>| {
            editor.as_ref().map_or_else(WrapMap::default, |editor| {
                editor.update(cx, |editor, _| {
                    editor.in_view(host, |editor| std::mem::take(&mut editor.wrap))
                })
            })
        };
        let (left, right) = (take(&self.base_editor, cx), take(&self.working, cx));
        let levels = level(hunks, folds, (&left, &right), color, missing, bar);
        for (editor, wrap) in [(&self.base_editor, left), (&self.working, right)] {
            if let Some(editor) = editor {
                editor.update(cx, |editor, _| {
                    editor.in_view(host, |editor| editor.wrap = wrap)
                });
            }
        }
        levels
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

    fn place_rows(
        &self,
        hunks: Vec<Hunk>,
        folds: Vec<Fold>,
        heights: &[usize],
        cx: &mut Context<Self>,
    ) -> Rows {
        let host = Some(cx.entity_id());
        let row_of = |editor: &Option<Entity<Editor>>, line: u32, cx: &mut Context<Self>| {
            let editor = editor.as_ref()?;
            Some(editor.update(cx, |editor, _| {
                editor.in_view(host, |editor| editor.wrap.line_to_row(line as usize))
            }))
        };
        // A side that has none of a block's lines has its empty rows there: the other one knows.
        let blocks = hunks
            .iter()
            .zip(heights)
            .map(|(hunk, height)| {
                let top = match hunk.new.is_empty() {
                    true => row_of(&self.base_editor, hunk.old.start, cx),
                    false => row_of(&self.working, hunk.new.start, cx),
                };
                let top = top.unwrap_or_default();
                top..top + height
            })
            .collect();
        let folds = folds
            .into_iter()
            .map(|fold| {
                let row = row_of(&self.working, fold.new.start, cx).unwrap_or_default();
                (fold, row)
            })
            .collect();
        Rows {
            hunks,
            blocks,
            folds,
        }
    }

    /// The side that moved since the last frame, or is about to, leads; of both, the one that led.
    pub(in crate::ui::diff) fn choose_driver(&mut self, cx: &Context<Self>) {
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
