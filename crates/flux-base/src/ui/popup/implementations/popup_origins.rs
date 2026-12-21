use gpui::{Pixels, Point, Window, point, px};
/// The middle of the window for a popup `width` wide, a third of the way down: where a menu
/// without a caret reads best.
pub fn window_middle(window: &Window, width: f32) -> Point<Pixels> {
    let size = window.viewport_size();
    point(size.width / 2. - px(width / 2.), size.height / 3.)
}
