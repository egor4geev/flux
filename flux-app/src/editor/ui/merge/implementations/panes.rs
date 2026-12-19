use std::ops::Range;
use std::time::Instant;

use crate::base::motion;
use crate::editor::model::merge::Block;
use crate::editor::ui::merge::{Flash, Panes};

impl Panes {
    /// Block `block`, which was `was`, has been decided; `lines` came into the result. True when
    /// it flashes: the caller wakes the view once the tint's hold is over ([`wake_after_hold`]).
    ///
    /// [`wake_after_hold`]: crate::editor::ui::merge::implementations::flash_wakeup::wake_after_hold
    pub(in crate::editor::ui::merge) fn flash(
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
            // Decided again as it glides (a side taken from the keyboard, the other left out):
            // from how it was before both, with the lines of both.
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
    pub(in crate::editor::ui::merge) fn flash_of(&self, block: usize) -> Option<&Flash> {
        self.flashes.iter().find(|flash| flash.block == block)
    }
}
