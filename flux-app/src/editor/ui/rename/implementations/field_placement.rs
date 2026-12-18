//! Where the field goes, over the symbol.

use gpui::{Bounds, Pixels, Point, point, px};

pub(in crate::editor::ui::rename) const WIDTH: f32 = 320.;

/// From the popover's left edge to the text in its field: the border, the padding, the field's
/// border and padding. The field is placed so that the name in it starts under the symbol.
const TEXT_INSET: f32 = 1. + 8. + 1. + 10.;

/// Gap between the symbol's line and the popover.
const OFFSET_Y: f32 = 4.;

/// Where the popover goes for a symbol at `symbol` on screen (its first character, a line high):
/// under its line, so that the name in the field starts under the symbol.
pub(in crate::editor::ui::rename) fn anchor_for(symbol: Bounds<Pixels>) -> Point<Pixels> {
    point(
        symbol.left() - px(TEXT_INSET),
        symbol.bottom() + px(OFFSET_Y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn the_name_in_the_field_starts_under_the_symbol() {
        let symbol = Bounds::new(point(px(200.), px(100.)), size(px(8.), px(21.)));
        let anchor = anchor_for(symbol);
        assert_eq!(anchor, point(px(200. - TEXT_INSET), px(125.)));
    }
}
