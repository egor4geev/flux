//! The colors of the blocks: a conflict, a change of one side, a decided one.

use gpui::Hsla;

use crate::model::merge::{Block, Pane, Tone};
use flux_base::motion;
use flux_base::theme::UiColors;

/// A block's color on a pane; `None` — the pane leaves it uncolored: the side didn't change it, or was left out.
pub(in crate::ui::merge) fn pane_color(block: &Block, pane: Pane, ui: &UiColors) -> Option<Hsla> {
    if let Some(side) = pane.side()
        && (!block.changed_on(side) || block.left_out(side))
    {
        return None;
    }
    Some(match block.tone() {
        Tone::Conflict => UiColors::tint(ui.diff_deleted, 0.13),
        Tone::Change => UiColors::tint(ui.accent, 0.13),
        Tone::Done => UiColors::tint(ui.diff_added, 0.11),
    })
}

/// A color on its way from `was` to `now` at `t` (0 → 1): one that comes fades in, one that goes
/// fades out.
pub(in crate::ui::merge) fn glide_color(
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
