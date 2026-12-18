use std::time::Instant;

use crate::agents::ui::transcript::Redraw;

/// A body unfolding (`open`) or folding away, from where it was (`from`, its shown share: a
/// fold reversed halfway goes on from there).
#[derive(Clone, Copy, Debug)]
pub(in crate::agents::ui::transcript) struct Fold {
    pub(in crate::agents::ui::transcript) since: Instant,
    pub(in crate::agents::ui::transcript) open: bool,
    pub(in crate::agents::ui::transcript) from: f32,
    pub(in crate::agents::ui::transcript) redraw: Redraw,
}
