use gpui::prelude::*;
use gpui::{Div, Hsla, Pixels, canvas, div, fill, point, px, size};

use flux_base::theme::{self, UiColors};

/// A side of a checkerboard square.
const CELL: f32 = 8.;

/// A line in the middle of the tab (loading, an error).
pub(in crate::ui::image_view) fn message(text: String, ui: UiColors) -> impl IntoElement {
    div()
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text)
}

/// The rounding of a picture in a tab.
pub(in crate::ui::image_view) const TAB_RADIUS: f32 = 3.;

/// `picture` as it stands in a tab: rounded a little, a thin line around it, a background under
/// the squares of a transparent one.
pub(in crate::ui::image_view) fn tab_frame(picture: Div, ui: UiColors) -> Div {
    let line = div()
        .absolute()
        .top(px(-1.))
        .left(px(-1.))
        .right(px(-1.))
        .bottom(px(-1.))
        .rounded(px(TAB_RADIUS + 1.))
        .border_1()
        .border_color(ui.divider);
    picture
        .rounded(px(TAB_RADIUS))
        .bg(UiColors::tint(ui.foreground, 0.04))
        .child(line)
}

/// Squares behind a picture with transparency; only those in sight are painted. The picture has a
/// background of its own for the darker ones, and the lighter keep out of its `rounded` corners:
/// gpui clips children to rectangles only.
pub(in crate::ui::image_view) fn checkerboard(ui: UiColors, rounded: f32) -> gpui::Canvas<()> {
    let light: Hsla = UiColors::tint(ui.foreground, 0.10);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let visible = bounds.intersect(&window.content_mask().bounds);
            if visible.size.width <= px(0.) || visible.size.height <= px(0.) {
                return;
            }
            let first_column = ((visible.left() - bounds.left()) / px(CELL)).floor() as i64;
            let last_column = ((visible.right() - bounds.left()) / px(CELL)).ceil() as i64;
            let first_row = ((visible.top() - bounds.top()) / px(CELL)).floor() as i64;
            let last_row = ((visible.bottom() - bounds.top()) / px(CELL)).ceil() as i64;
            for row in first_row..last_row {
                for column in first_column..last_column {
                    if (row + column) % 2 != 0 {
                        continue;
                    }
                    let origin = point(
                        bounds.left() + px(column as f32 * CELL),
                        bounds.top() + px(row as f32 * CELL),
                    );
                    let cell = gpui::Bounds::new(origin, size(px(CELL), px(CELL)));
                    if in_corner(cell.intersect(&bounds), bounds, rounded) {
                        continue;
                    }
                    let cell = cell.intersect(&visible);
                    if cell.size.width > px(0.) && cell.size.height > px(0.) {
                        window.paint_quad(fill(cell, light));
                    }
                }
            }
        },
    )
}

/// Whether `cell` reaches into a corner of `bounds` rounded by `radius`.
fn in_corner(cell: gpui::Bounds<Pixels>, bounds: gpui::Bounds<Pixels>, radius: f32) -> bool {
    let radius = px(radius);
    let side = cell.left() < bounds.left() + radius || cell.right() > bounds.right() - radius;
    let end = cell.top() < bounds.top() + radius || cell.bottom() > bounds.bottom() - radius;
    side && end
}
