//! Painting a row of the graph: its lanes, lines and the commit's node.

use gpui::{
    AnyElement, BorderStyle, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled, canvas, fill,
    point, px, quad, size,
};

use crate::base::theme::UiColors;
use crate::git::model::graph::GraphRow;

/// Width of a lane.
pub const LANE_WIDTH: f32 = 14.;

/// A cell is at most this many lanes wide: a history with dozens of parallel branches doesn't push
/// the messages off the screen (the lanes beyond are cut off).
const MAX_LANES: usize = 16;

const NODE_SIZE: f32 = 7.;

const LINE_WIDTH: f32 = 1.5;

/// The width of a row's graph cell, in pixels.
pub fn cell_width(row: &GraphRow) -> f32 {
    row.lanes.clamp(1, MAX_LANES) as f32 * LANE_WIDTH
}

/// Paints a row of the graph: `row_height` tall, [`cell_width`] wide. `head` — the commit is HEAD
/// (its node is drawn hollow, as in JetBrains).
pub fn render_cell(row: &GraphRow, row_height: f32, head: bool, ui: &UiColors) -> AnyElement {
    let width = cell_width(row);
    let row = row.clone();
    let palette = ui.graph_lanes;
    let background = ui.island;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            paint_row(&row, bounds, head, &palette, background, window)
        },
    )
    .w(px(width))
    .h(px(row_height))
    .into_any_element()
}

fn lane_x(bounds: &Bounds<Pixels>, lane: u32) -> Pixels {
    bounds.left() + px(lane as f32 * LANE_WIDTH + LANE_WIDTH / 2.)
}

fn paint_row(
    row: &GraphRow,
    bounds: Bounds<Pixels>,
    head: bool,
    palette: &[Hsla; 8],
    background: Hsla,
    window: &mut gpui::Window,
) {
    let color = |index: u32| palette[index as usize % palette.len()];
    let max = MAX_LANES as u32;
    let (top, middle, bottom) = (
        bounds.top(),
        bounds.top() + bounds.size.height / 2.,
        bounds.bottom(),
    );
    let mut line = |from: u32, to: u32, y0: Pixels, y1: Pixels, color: Hsla| {
        if from >= max && to >= max {
            return;
        }
        let mut path = PathBuilder::stroke(px(LINE_WIDTH));
        path.move_to(point(lane_x(&bounds, from.min(max)), y0));
        path.line_to(point(lane_x(&bounds, to.min(max)), y1));
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    for segment in &row.top {
        line(segment.from, segment.to, top, middle, color(segment.color));
    }
    for segment in &row.bottom {
        line(
            segment.from,
            segment.to,
            middle,
            bottom,
            color(segment.color),
        );
    }
    let lane = (row.lane as u32).min(max);
    let center = point(lane_x(&bounds, lane), middle);
    let node = Bounds::new(
        point(center.x - px(NODE_SIZE / 2.), center.y - px(NODE_SIZE / 2.)),
        size(px(NODE_SIZE), px(NODE_SIZE)),
    );
    let node_color = color(row.color);
    if head {
        window.paint_quad(quad(
            node,
            px(NODE_SIZE / 2.),
            background,
            px(1.5),
            node_color,
            BorderStyle::Solid,
        ));
    } else {
        window.paint_quad(fill(node, node_color).corner_radii(px(NODE_SIZE / 2.)));
    }
}
