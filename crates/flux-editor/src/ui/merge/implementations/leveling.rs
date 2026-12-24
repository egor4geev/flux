//! The rows and the colors of a frame, and the panes that follow the one that leads.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Context, Entity, Point, Window, canvas, point};

use crate::Editor;
use crate::diff_view::Decorations;
use crate::model::merge::{Pane, level, word_ranges};
use crate::ui::merge::{MergeView, Panes, State};
use crate::wrap::{Anchor, Gap};
use flux_base::theme::{Theme, UiColors};

/// The changed words of a side that waits, over the color of its lines.
const WORDS: f32 = 0.2;

impl MergeView {
    /// Lays out the rows of this frame before the texts are drawn, and hands them their colors. What is at the top
    /// stays there.
    pub(in crate::ui::merge) fn prepare(&mut self, window: &Window, cx: &mut Context<Self>) {
        let host = Some(cx.entity_id());
        let ui = Theme::ui(cx);
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        // The flashes that have ended are dropped: no frames once nothing moves.
        panes.flashes.retain(|flash| !flash.done());
        panes.see_carets(cx);
        panes.choose_driver(host, cx);
        let lines = panes
            .editors()
            .map(|editor| editor.read(cx).document.text().len_lines() as u32);
        let levels = level(&panes.model.blocks, lines, |block, pane| {
            panes.color(block, pane, &ui, window).map(Into::into)
        });
        panes.rows = levels.blocks;
        for (editor, gaps) in panes.editors().into_iter().zip(levels.gaps) {
            space(editor, gaps, cx);
        }
        reach_alike(panes, cx);
        for (pane, editor) in Pane::ALL.into_iter().zip(panes.editors()) {
            let decorations = decorations(panes, pane, &ui, window, cx);
            editor.update(cx, |editor, _| {
                editor.frame_decorations = Some(Rc::new(decorations))
            });
        }
    }

    /// After the pane that leads and before the other two, in the order they are laid out: they go where it is now.
    pub(in crate::ui::merge) fn render_link(
        &self,
        panes: &Panes,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let host = Some(cx.entity_id());
        let editors = panes.editors().map(Entity::clone);
        let driver = panes.driver as usize;
        let link = canvas(
            move |_, _, cx| {
                let scroll = editors[driver].read(cx).scroll_in(host);
                for (at, editor) in editors.iter().enumerate() {
                    if at != driver {
                        editor.update(cx, |editor, _| {
                            editor.in_view(host, |editor| editor.rest_at(scroll))
                        });
                    }
                }
            },
            |_, _, _, _| {},
        );
        link.absolute().size_0()
    }

    /// Where the texts are scrolled in this frame, once they are laid out.
    pub(in crate::ui::merge) fn settled(&mut self, cx: &Context<Self>) -> Point<f32> {
        let host = Some(cx.entity_id());
        let State::Ready(panes) = &mut self.state else {
            return point(0., 0.);
        };
        let scrolls = panes
            .editors()
            .map(|editor| editor.read(cx).scroll_in(host));
        panes.synced = Some(scrolls);
        scrolls[panes.driver as usize]
    }
}

/// Gives a pane its empty rows; the line at the top stays there.
fn space(editor: &Entity<Editor>, gaps: Vec<Gap>, cx: &mut App) {
    editor.update(cx, |editor, _| {
        let anchor = Anchor::of(&editor.wrap, editor.scroll.y);
        if editor.wrap.set_gaps(gaps.into()) {
            editor.scroll.y = anchor.offset(&editor.wrap);
        }
    });
}

/// Sideways, each pane goes as far as the longest line of all: they scroll together.
fn reach_alike(panes: &Panes, cx: &mut App) {
    let widths = panes.editors().map(|editor| {
        let layout = editor.read(cx).layout.as_ref();
        layout.map_or(0., |layout| layout.widest())
    });
    let widest = widths.into_iter().fold(0., f32::max);
    for editor in panes.editors() {
        editor.update(cx, |editor, _| editor.reach = widest);
    }
}

/// What a pane draws under its text.
fn decorations(panes: &Panes, pane: Pane, ui: &UiColors, window: &Window, cx: &App) -> Decorations {
    let editor = panes.editors()[pane as usize];
    let text = editor.read(cx).document.text();
    let mut decorations = Decorations::default();
    for (index, block) in panes.model.blocks.iter().enumerate() {
        let range = match pane.side() {
            Some(side) => block.lines(side),
            None => &block.result,
        };
        let lines = range.start as usize..range.end as usize;
        if panes.current() == Some(index) {
            decorations.numbers = Some((lines.clone(), ui.accent_text));
        }
        if let Some(color) = panes.color(index, pane, ui, window) {
            decorations.lines.push((lines.clone(), color));
        }
        // The only scrollbar is on the right: it marks every block that waits.
        if pane == Pane::Right && block.pending() {
            let mark = match block.is_conflict() {
                true => ui.diff_deleted,
                false => ui.accent,
            };
            decorations.marks.push((lines.clone(), mark));
        }
        let Some(side) = pane.side() else {
            // The lines a decision brought, over the block's color.
            if let Some(flash) = panes.flash_of(index)
                && !flash.lines.is_empty()
            {
                let lines = flash.lines.start as usize..flash.lines.end as usize;
                let tint = UiColors::tint(ui.diff_added, 0.14 * flash.tint(window));
                decorations.lines.push((lines, tint));
            }
            continue;
        };
        if block.left_out(side) {
            decorations.quiet.push(lines);
        } else if block.is_conflict()
            && block.offers(side)
            && let Some(words) = panes.words.get(index)
        {
            let words = match pane {
                Pane::Right => &words.1,
                _ => &words.0,
            };
            let color = UiColors::tint(ui.diff_deleted, WORDS);
            let words = word_ranges(text, range.start, words, color);
            decorations.words.extend(words);
        }
    }
    decorations
}
