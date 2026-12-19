use gpui::{Pixels, Point, point, px};

/// Where a popup opened from a header button goes: under the button, from the click.
pub(in crate::agents::ui::console) fn under(position: Point<Pixels>) -> Point<Pixels> {
    point(position.x - px(16.), position.y + px(16.))
}
