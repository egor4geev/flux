//! The colors of blocks and bands.

use gpui::Hsla;

use crate::base::motion;
use crate::base::theme::UiColors;
use crate::editor::model::merge::{Block, Side, Take};

/// A block's colors in a pane — a side's, or the result's (`None`): its lines' background and the
/// line marking where the pane has none of its lines; `None` when the pane leaves it uncolored.
pub(in crate::editor::ui::merge) fn block_colors(
    block: &Block,
    side: Option<Side>,
    ui: &UiColors,
) -> Option<(Hsla, Hsla)> {
    let pending = match side {
        None => block.pending(),
        Some(side) => {
            if !block.changed_on(side) || block.take(side) == Take::Ignored && !block.pending() {
                return None;
            }
            side_pending(block, side)
        }
    };
    Some(if pending {
        (ui.diff_conflict_bg, ui.diff_conflict)
    } else {
        (ui.diff_resolved_bg, ui.diff_deleted)
    })
}

/// The side of a conflict still waits for a decision.
pub(in crate::editor::ui::merge) fn side_pending(block: &Block, side: Side) -> bool {
    block.is_conflict() && block.take(side) == Take::Pending
}

/// The color of the band joining a side's block to the result; `None` — no band.
pub(in crate::editor::ui::merge) fn band_color(
    block: &Block,
    side: Side,
    ui: &UiColors,
) -> Option<Hsla> {
    (block.changed_on(side) && block.take(side) != Take::Ignored).then(|| {
        if side_pending(block, side) {
            ui.diff_conflict_bg
        } else {
            ui.diff_resolved_bg
        }
    })
}

/// A color on its way from `was` to `now` at `t` (0 → 1): one that comes fades in, one that goes
/// fades out.
pub(in crate::editor::ui::merge) fn glide_color(
    was: Option<Hsla>,
    now: Option<Hsla>,
    t: f32,
) -> Option<Hsla> {
    let clear = Hsla::transparent_black();
    match (was, now) {
        (Some(was), Some(now)) => Some(motion::mix(was, now, t)),
        (Some(was), None) => Some(motion::mix(was, clear, t)),
        (None, Some(now)) => Some(motion::mix(clear, now, t)),
        (None, None) => None,
    }
}
