//! Painting the bands between the panes and their buttons.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{Bounds, Hsla, PathBuilder, Pixels, Window, div, point, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::editor::ui::merge::{Band, STRIP_BUTTON};

/// The top of a strip button: at the block's first line on the side, or centered on its boundary
/// when the side has no lines there.
pub(in crate::editor::ui::merge) fn button_top(lines: &Range<u32>, scroll: f32) -> f32 {
    let lh = theme::LINE_HEIGHT;
    let top = lines.start as f32 * lh - scroll;
    if lines.is_empty() {
        top - STRIP_BUTTON / 2.
    } else {
        top + (lh - STRIP_BUTTON) / 2.
    }
}

/// A band from a block on the left edge to its block on the right edge: S-curves along the top
/// and the bottom, as the connectors of JetBrains' merge window.
pub(in crate::editor::ui::merge) fn paint_band(
    bounds: Bounds<Pixels>,
    band: &Band,
    color: Hsla,
    window: &mut Window,
) {
    let x0 = bounds.left();
    let x1 = bounds.right();
    let xm = (x0 + x1) / 2.;
    let y = |offset: f32| bounds.top() + px(offset);
    let (lt, lb, rt, rb) = (
        y(band.left_top),
        y(band.left_bottom),
        y(band.right_top),
        y(band.right_bottom),
    );
    // An empty side still gets a sliver, so the band shows where the lines go.
    let (lb, rb) = (lb.max(lt + px(1.)), rb.max(rt + px(1.)));
    let mut path = PathBuilder::fill();
    path.move_to(point(x0, lt));
    path.curve_to(point(xm, (lt + rt) / 2.), point(xm, lt));
    path.curve_to(point(x1, rt), point(xm, rt));
    path.line_to(point(x1, rb));
    path.curve_to(point(xm, (lb + rb) / 2.), point(xm, rb));
    path.curve_to(point(x0, lb), point(xm, lb));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// A small button on a strip: an icon on hover backdrop.
pub(in crate::editor::ui::merge) fn strip_button(
    id: impl Into<gpui::ElementId>,
    name: IconName,
    color: Hsla,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .size(px(STRIP_BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_XS))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .child(icon(name, color).size(px(11.)))
}
