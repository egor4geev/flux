use flux_plugin::api::ui::PinnedSpec;
use gpui::prelude::*;
use gpui::{AnyElement, div, px};

/// At most this many pieces of the line are in sight.
pub(in crate::plugins::ui::conversation) const PIECES: u32 = 4;

/// The line's height and the gap between its pieces.
const LINE: f32 = 32.;

const GAP: f32 = 2.;

/// The line on the bar's left: a piece per pinned message, the shown one lit.
pub(in crate::plugins::ui::conversation::pinned) fn line(
    pinned: &PinnedSpec,
    accent: gpui::Hsla,
) -> AnyElement {
    let count = pinned.count.max(1);
    let lit = lit_piece(pinned.position, count);
    let (first, shown) = pieces_in_sight(lit, count);
    let piece = (LINE - GAP * (shown.min(PIECES) as f32 - 1.)) / shown.min(PIECES) as f32;
    div()
        .flex_none()
        .w(px(2.))
        .h(px(LINE))
        .flex()
        .flex_col()
        .gap(px(GAP))
        .overflow_hidden()
        .children((first..first + shown).map(|ix| {
            div()
                .flex_none()
                .w_full()
                .h(px(piece))
                .rounded(px(1.))
                .bg(match ix == lit {
                    true => accent,
                    false => accent.opacity(0.35),
                })
        }))
        .into_any_element()
}

/// The lit piece, from the top: the newest pinned message (position 0) is the lowest.
pub(in crate::plugins::ui::conversation) fn lit_piece(position: u32, count: u32) -> u32 {
    count
        .saturating_sub(1)
        .saturating_sub(position.min(count.saturating_sub(1)))
}

/// The pieces in sight, from the top: the first one and how many — all of them up to
/// [`PIECES`]; more scroll so the lit one stays in sight, third from the top where it can.
pub(in crate::plugins::ui::conversation) fn pieces_in_sight(lit: u32, count: u32) -> (u32, u32) {
    if count <= PIECES {
        return (0, count);
    }
    let first = lit.saturating_sub(2).min(count - PIECES);
    (first, PIECES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_pinned_is_the_lowest_piece_and_the_line_scrolls_with_it() {
        assert_eq!(lit_piece(0, 3), 2);
        assert_eq!(lit_piece(2, 3), 0);
        assert_eq!(lit_piece(0, 1), 0);
        assert_eq!(pieces_in_sight(1, 3), (0, 3));
        // Seven pinned: the newest shows the lowest four; going older, the lit one stays third.
        assert_eq!(pieces_in_sight(lit_piece(0, 7), 7), (3, 4));
        assert_eq!(pieces_in_sight(lit_piece(3, 7), 7), (1, 4));
        assert_eq!(pieces_in_sight(lit_piece(6, 7), 7), (0, 4));
    }
}
