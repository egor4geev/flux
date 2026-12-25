//! Painting a row of the graph: its lanes, curves and the commit's node.

use gpui::{
    AnyElement, BorderStyle, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled, Window,
    canvas, fill, point, px, quad, size,
};

use crate::model::graph::GraphRow;
use flux_base::theme::UiColors;

/// Width of a lane.
const LANE: f32 = 12.;

/// Before the first lane's middle, and after the last one's.
const SIDE: f32 = 9.;

/// The texts of the rows start at one line while the graph has at most this many lanes; a wider row moves its own.
const ALIGNED: usize = 6;

/// A cell is at most this many lanes wide: a history with dozens of parallel branches doesn't push
/// the messages off the screen (the lanes beyond are cut off).
const MOST: usize = 16;

const NODE: f32 = 3.8;

/// The node of HEAD is a ring.
const HEAD: f32 = 5.8;

const LINE: f32 = 1.6;

/// The width of a row's cell in a graph that is `widest` lanes wide, in pixels.
pub fn cell_width(row: &GraphRow, widest: usize) -> f32 {
    let lanes = row.lanes.max(widest.min(ALIGNED)).clamp(1, MOST);
    2. * SIDE + (lanes - 1) as f32 * LANE + 5.
}

/// Paints a row of the graph: `height` tall, `width` wide ([`cell_width`]). `head` — the commit is HEAD.
pub fn render_cell(
    row: &GraphRow,
    width: f32,
    height: f32,
    head: bool,
    ui: &UiColors,
) -> AnyElement {
    let row = row.clone();
    let palette = ui.graph_lanes;
    let background = ui.editor;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            paint_row(&row, bounds, head, &palette, background, window)
        },
    )
    .flex_none()
    .w(px(width))
    .h(px(height))
    .into_any_element()
}

/// In place of the graph when a filter leaves gaps in the history: the commit's dot.
pub fn dot(height: f32, ui: &UiColors) -> AnyElement {
    let color = ui.text_muted;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            window.paint_quad(fill(node(bounds.center(), NODE), color).corner_radii(px(NODE)))
        },
    )
    .flex_none()
    .w(px(22.))
    .h(px(height))
    .into_any_element()
}

fn node(center: gpui::Point<Pixels>, radius: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(center.x - px(radius), center.y - px(radius)),
        size(px(2. * radius), px(2. * radius)),
    )
}

/// The middle of a lane.
fn lane_x(bounds: &Bounds<Pixels>, lane: u32) -> Pixels {
    bounds.left() + px(lane as f32 * LANE + SIDE)
}

/// A line of half a row: straight in its lane, a curve from one to another.
fn paint_line(
    window: &mut Window,
    (x0, y0): (Pixels, Pixels),
    (x1, y1): (Pixels, Pixels),
    color: Hsla,
) {
    if x0 == x1 {
        let line = Bounds::new(point(x0 - px(LINE / 2.), y0), size(px(LINE), y1 - y0));
        return window.paint_quad(fill(line, color));
    }
    let mut path = PathBuilder::stroke(px(LINE));
    path.move_to(point(x0, y0));
    path.cubic_bezier_to(
        point(x1, y1),
        point(x0, y0 + (y1 - y0) * 0.55),
        point(x1, y0 + (y1 - y0) * 0.45),
    );
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn paint_row(
    row: &GraphRow,
    bounds: Bounds<Pixels>,
    head: bool,
    palette: &[Hsla; 8],
    background: Hsla,
    window: &mut Window,
) {
    let color = |lane: u32| palette[lane as usize % palette.len()];
    let most = MOST as u32;
    let middle = bounds.top() + bounds.size.height / 2.;
    let halves = [
        (&row.top, bounds.top(), middle),
        (&row.bottom, middle, bounds.bottom()),
    ];
    for (segments, y0, y1) in halves {
        for segment in segments {
            if segment.from >= most && segment.to >= most {
                continue;
            }
            let from = (lane_x(&bounds, segment.from.min(most)), y0);
            let to = (lane_x(&bounds, segment.to.min(most)), y1);
            paint_line(window, from, to, color(segment.from.max(segment.to)));
        }
    }
    let lane = row.lane as u32;
    let center = point(lane_x(&bounds, lane.min(most)), middle);
    let (radius, inside, line, rim) = match head {
        true => (HEAD, background, 2.4, color(lane)),
        false => (NODE + 0.6, color(lane), 1.2, background),
    };
    window.paint_quad(quad(
        node(center, radius),
        px(radius),
        inside,
        px(line),
        rim,
        BorderStyle::Solid,
    ));
}
