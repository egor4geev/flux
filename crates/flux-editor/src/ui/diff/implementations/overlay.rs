//! What lies over the texts once they are laid out: the bars of the folded lines, the blocks'
//! buttons, the hatch of a side that has no text.

use gpui::prelude::*;
use gpui::{AnyElement, Bounds, ClickEvent, Context, Div, Pixels, Window, canvas, div, px};

use crate::model::diff::{Fold, open};
use crate::ui::diff::{DiffView, RevertChange, hatch};
use flux_base::components as ui;
use flux_base::i18n::{tr, trn};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

/// The strip between the sides: the blocks' buttons.
pub(in crate::ui::diff) const MIDDLE: f32 = 46.;

/// The room the scrollbar keeps at the right of the texts.
const LANE: f32 = 14.;

/// A button of a block.
const BUTTON: f32 = 19.;

/// The text of a fold's bar.
const BAR_TEXT: f32 = 11.5;

impl DiffView {
    /// The last child of the texts' row: it is made after they are laid out, where they are in this
    /// frame.
    pub(in crate::ui::diff) fn render_overlay(
        &self,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        canvas(
            move |bounds, window, cx| {
                let mut overlay = view.update(cx, |view, cx| view.overlay(bounds, window, cx));
                overlay.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
                overlay
            },
            |_, mut overlay, window, cx| overlay.paint(window, cx),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    fn overlay(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let lh = theme::line_height();
        let scroll = self.settled(cx).y;
        let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        // The top of a row that is on screen.
        let shown = |row: usize| {
            let top = row as f32 * lh - scroll;
            (top > -lh && top < height).then_some(top)
        };
        let middle = (width - MIDDLE) / 2.;
        let rows = self.rows.clone();
        let mut over: Vec<AnyElement> = Vec::new();
        if !self.unified && self.texts().len() == 1 {
            let lines = rows
                .hunks
                .first()
                .map_or(0, |hunk| hunk.old.len().max(hunk.new.len()));
            let side = div()
                .absolute()
                .top(px(-scroll))
                .h(px(lines as f32 * lh))
                .w(px(middle))
                .bg(hatch(&ui, window));
            over.push(match self.working.is_some() {
                true => side.left_0().into_any_element(),
                false => side.right_0().into_any_element(),
            });
        }
        for (fold, row) in &rows.folds {
            if let Some(top) = shown(*row) {
                let bar = self.fold_bar(fold, ui, cx).top(px(top)).h(px(lh));
                // The texts fill the bar's row on their own; the strip between them is left.
                let strip = div()
                    .absolute()
                    .left(px(middle))
                    .top(px(top))
                    .w(px(MIDDLE))
                    .h(px(lh))
                    .bg(ui.hover);
                over.extend((!self.unified).then(|| strip.into_any_element()));
                over.push(bar.into_any_element());
            }
        }
        let first = rows
            .tops
            .partition_point(|row| shown(*row).is_none() && (*row as f32) * lh < scroll);
        for (index, row) in rows.tops.iter().enumerate().skip(first) {
            let Some(top) = shown(*row) else {
                break;
            };
            let Some(buttons) = self.block_buttons(index, ui, window, cx) else {
                continue;
            };
            let place = buttons.absolute().top(px(top)).h(px(lh));
            over.push(match self.unified {
                false => place.left(px(middle)).w(px(MIDDLE)).into_any_element(),
                true => place
                    .right(px(LANE))
                    .px(px(2.))
                    .rounded(px(ui::RADIUS_XS))
                    .border_1()
                    .border_color(ui.divider)
                    .bg(ui.editor)
                    .into_any_element(),
            });
        }
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .font_family(theme::ui_font())
            .children(over)
            .into_any_element()
    }

    /// "7 unchanged lines": a click shows them.
    fn fold_bar(&self, fold: &Fold, ui: UiColors, cx: &Context<Self>) -> gpui::Stateful<Div> {
        // The empty line after the last line break isn't one to speak of.
        let ends = self
            .model
            .as_ref()
            .is_some_and(|model| fold.old.end >= model.old_lines && model.base.ends_with('\n'));
        let count = fold.old.len() - usize::from(ends);
        let lines = fold.old.clone();
        div()
            .id(("diff-fold", fold.old.start as usize))
            .group("diff-fold")
            .absolute()
            .left_0()
            .right(px(LANE))
            .pl(px(14.))
            .flex()
            .items_center()
            .gap(px(7.))
            .text_size(px(BAR_TEXT))
            .text_color(ui.text_muted)
            .cursor_pointer()
            .block_mouse_except_scroll()
            .hover(move |bar| bar.text_color(ui.foreground))
            .tooltip(ui::tooltip(tr("Show Lines"), None))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                open(&mut this.opened, lines.clone());
                cx.notify();
            }))
            .child(
                icon(IconName::ExpandAll, ui.text_muted)
                    .size(px(13.))
                    .group_hover("diff-fold", move |icon| icon.text_color(ui.foreground)),
            )
            .child(trn(count, "{n} unchanged line", "{n} unchanged lines"))
    }

    /// The buttons at a block's first row: take it back, include it in the commit.
    fn block_buttons(
        &self,
        index: usize,
        ui: UiColors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let model = self.model.as_ref()?;
        if self.reverted_index(model) == Some(index) {
            return None;
        }
        // The whole file is the block: it goes back as a file, after a question.
        let whole = self.new_file || self.working.is_none();
        let can_revert = match whole {
            true => self.can_roll_back(cx),
            false => self.can_revert(),
        };
        let hunk = model.hunks.get(index).filter(|_| self.has_checkboxes(cx));
        if !can_revert && hunk.is_none() {
            return None;
        }
        let button = |id: &'static str| {
            div()
                .id((id, index))
                .flex_none()
                .size(px(BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_XS))
                .cursor_pointer()
                .hover(move |button| button.bg(ui.hover))
        };
        let revert = can_revert.then(|| {
            let label = match self.is_proposal() {
                true => tr("Reject This Change"),
                false => tr("Revert Change"),
            };
            let keys = self.shortcut(&RevertChange, window, cx);
            button("diff-revert")
                .tooltip(ui::tooltip(label, keys))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| match whole {
                    true => this.roll_back_file(cx),
                    false => this.revert(index, cx),
                }))
                .child(icon(IconName::Rollback, ui.text_muted).size(px(13.)))
        });
        let include = hunk.map(|hunk| {
            let included = self.git.read(cx).is_hunk_included(&self.key, hunk);
            let state = ui::CheckState::from_bool(included);
            button("diff-include")
                .tooltip(ui::tooltip(tr("Include in Commit"), None))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_hunk(index, cx)),
                )
                .child(ui::small_checkbox(("hunk-check", index), state, ui))
        });
        Some(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .block_mouse_except_scroll()
                .children(revert)
                .children(include),
        )
    }
}
