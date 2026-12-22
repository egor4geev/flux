//! Where a popup goes: its anchor, the room on each side, the side it fits.

use gpui::{Pixels, px};

use crate::ui::popup::{Anchor, Side};

/// Distance between a popup and its line, and between neighboring popups.
pub const POPUP_GAP: f32 = 4.;

/// A popup keeps this far from the window edges.
pub const WINDOW_MARGIN: f32 = 8.;

/// The space for a popup above and below the line, within a window of height `window_height`.
pub fn space(anchor: &Anchor, window_height: Pixels) -> (Pixels, Pixels) {
    let margin = px(POPUP_GAP + WINDOW_MARGIN);
    let above = (anchor.line_top - margin).max(px(0.));
    let below = (window_height - anchor.line_bottom - margin).max(px(0.));
    (above, below)
}

/// The side for a popup of height `height`: `preferred` if it fits there, otherwise the other one if
/// it fits, otherwise the roomier one. Also returns the space on that side (the popup's height
/// limit).
pub fn side(
    anchor: &Anchor,
    height: Pixels,
    window_height: Pixels,
    preferred: Side,
) -> (Side, Pixels) {
    let (above, below) = space(anchor, window_height);
    let room = |side| match side {
        Side::Above => above,
        Side::Below => below,
    };
    let other = match preferred {
        Side::Above => Side::Below,
        Side::Below => Side::Above,
    };
    let side = if room(preferred) >= height {
        preferred
    } else if room(other) >= height || room(other) > room(preferred) {
        other
    } else {
        preferred
    };
    (side, room(side))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor_at(top: f32) -> Anchor {
        Anchor {
            x: px(100.),
            line_top: px(top),
            line_bottom: px(top + 21.),
        }
    }

    #[test]
    fn popups_go_where_they_fit() {
        let window = px(800.);
        // Near the top: below, as preferred.
        assert_eq!(
            side(&anchor_at(100.), px(200.), window, Side::Below).0,
            Side::Below
        );
        // Near the bottom: the menu flips above the line.
        let (side_, room) = side(&anchor_at(700.), px(200.), window, Side::Below);
        assert_eq!(side_, Side::Above);
        assert_eq!(room, px(700. - 12.));
        // A hover prefers above, but the first lines have no room there.
        assert_eq!(
            side(&anchor_at(40.), px(150.), window, Side::Above).0,
            Side::Below
        );
        // Fits nowhere: the roomier side, limited by its space.
        let (side_, room) = side(&anchor_at(300.), px(1000.), window, Side::Above);
        assert_eq!(side_, Side::Below);
        assert_eq!(room, px(800. - 321. - 12.));
    }
}
