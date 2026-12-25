use std::ops::Range;
use std::time::Instant;

use gpui::{App, Entity, EntityId, Hsla, Window};

use crate::Editor;
use crate::model::merge::{Block, Pane, Spot};
use crate::ui::merge::{Flash, Panes, glide_color, pane_color};
use flux_base::motion;
use flux_base::theme::UiColors;

impl Panes {
    /// The editors, from left to right (as [`Pane::ALL`]).
    pub(in crate::ui::merge) fn editors(&self) -> [&Entity<Editor>; 3] {
        [&self.left, &self.result, &self.right]
    }

    /// Block `block`, which was `was`, has been decided; `lines` came into the result. True when
    /// it flashes: the caller wakes the view once the tint's hold is over ([`wake_after_hold`]).
    ///
    /// [`wake_after_hold`]: crate::ui::merge::implementations::flash_wakeup::wake_after_hold
    pub(in crate::ui::merge) fn flash(
        &mut self,
        block: usize,
        was: Block,
        lines: Range<u32>,
    ) -> bool {
        if !motion::enabled() {
            return false;
        }
        self.flashes.retain(|flash| !flash.done());
        match self.flashes.iter_mut().find(|flash| flash.block == block) {
            // Decided again as it glides (a side taken, the other left out): from how it was before
            // both, with the lines of both.
            Some(_) if lines.is_empty() => {}
            Some(flash) if flash.lines.is_empty() => flash.lines = lines,
            Some(flash) => {
                flash.lines = flash.lines.start.min(lines.start)..flash.lines.end.max(lines.end)
            }
            None => self.flashes.push(Flash {
                block,
                was,
                lines,
                since: Instant::now(),
            }),
        }
        true
    }

    /// Block `block`'s flash, if it has one.
    pub(in crate::ui::merge) fn flash_of(&self, block: usize) -> Option<&Flash> {
        self.flashes.iter().find(|flash| flash.block == block)
    }

    /// The color of block `block` on a pane: as the block is, or on its way there from how it was.
    pub(in crate::ui::merge) fn color(
        &self,
        block: usize,
        pane: Pane,
        ui: &UiColors,
        window: &Window,
    ) -> Option<Hsla> {
        let now = pane_color(&self.model.blocks[block], pane, ui);
        match self.flash_of(block) {
            Some(flash) => glide_color(pane_color(&flash.was, pane, ui), now, flash.glide(window)),
            None => now,
        }
    }

    fn heads(&self, cx: &App) -> [usize; 3] {
        self.editors()
            .map(|editor| editor.read(cx).document.selection().primary().head)
    }

    /// The carets were moved by the tool itself: they say nothing about where the user went.
    pub(in crate::ui::merge) fn forget_carets(&mut self, cx: &App) {
        self.carets = self.heads(cx);
    }

    /// The caret that moved says what the current block is.
    pub(in crate::ui::merge) fn see_carets(&mut self, cx: &App) {
        let heads = self.heads(cx);
        let moved = (0..3).find(|&at| heads[at] != self.carets[at]);
        self.carets = heads;
        if let Some(at) = moved {
            let text = self.editors()[at].read(cx).document.text();
            let line = text.char_to_line(heads[at].min(text.len_chars())) as u32;
            self.spot = self.model.spot(Pane::ALL[at], line);
        }
    }

    /// The block whose numbers stand out.
    pub(in crate::ui::merge) fn current(&self) -> Option<usize> {
        let Spot { index, on } = self.spot;
        (on && index < self.model.blocks.len()).then_some(index)
    }

    /// The pane that moved since the last frame, or is about to, leads; of several, the one that led.
    pub(in crate::ui::merge) fn choose_driver(&mut self, host: Option<EntityId>, cx: &App) {
        let Some(synced) = self.synced else {
            return;
        };
        let editors = self.editors();
        let moved: Vec<usize> = (0..3)
            .filter(|&at| editors[at].read(cx).leaves(host, synced[at]))
            .collect();
        if let [alone] = moved[..] {
            self.driver = Pane::ALL[alone];
        }
    }
}
