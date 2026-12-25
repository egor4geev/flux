//! The backdrops of code and keys, painted under their text.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    BorderStyle, Bounds, TextAlign, TextLayout, Window, canvas, point, px, quad, size,
    transparent_black,
};

use crate::model::markdown_preview::{PILL_INSET, Pill, SWATCH_SIZE};
use flux_base::theme::UiColors;

const PILL_RADIUS: f32 = 5.;

/// A backdrop's height as a share of the text's size.
const PILL_HEIGHT: f32 = 1.36;

/// The backdrops of `pills` in the text laid out as `layout`: goes under it, in the same box.
pub(in crate::ui::markdown_preview) fn pill_backdrops(
    pills: Vec<Pill>,
    layout: TextLayout,
    ui: UiColors,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            for pill in &pills {
                paint(pill, &layout, ui, window);
            }
        },
    )
    .absolute()
    .size_full()
}

fn paint(pill: &Pill, layout: &TextLayout, ui: UiColors, window: &mut Window) {
    let (Some(line), Some(place)) = (
        layout.line_layout_for_index(pill.range.start),
        layout.position_for_index(pill.line),
    ) else {
        return;
    };
    let text = &line.unwrapped_layout;
    let x = |index: usize| f32::from(text.x_for_index(index));
    let rows = rows(
        line.wrap_boundaries
            .iter()
            .map(|wrap| text.runs[wrap.run_ix].glyphs[wrap.glyph_ix].index),
        text.len,
    );
    let bounds = layout.bounds();
    let align = window.text_style().text_align;
    let scale = window.scale_factor();
    // On whole pixels of the screen: the edges stay sharp.
    let snap = |value: f32| px((value * scale).round() / scale);
    let line_height = f32::from(layout.line_height());
    let height = (f32::from(text.font_size) * PILL_HEIGHT).min(line_height - 1.);
    let swatch_room = PILL_INSET + SWATCH_SIZE;
    let before = PILL_INSET + pill.swatch.map_or(0., |_| swatch_room);
    let range = pill.range.start - pill.line..pill.range.end - pill.line;
    for (row, edges) in pieces(&range, &rows, before, x) {
        let free = f32::from(bounds.size.width) - (x(rows[row].end) - x(rows[row].start));
        let left = f32::from(bounds.left())
            + match align {
                TextAlign::Left => 0.,
                TextAlign::Center => free / 2.,
                TextAlign::Right => free,
            };
        let middle = f32::from(place.y) + (row as f32 + 0.5) * line_height;
        let backdrop = Bounds {
            origin: point(snap(left + edges.start), snap(middle - height / 2.)),
            size: size(snap(edges.end - edges.start), snap(height)),
        };
        let (color, border) = match pill.key {
            true => (ui.keycap, ui.keycap_border),
            false => (ui.pressed, transparent_black()),
        };
        window.paint_quad(quad(
            backdrop,
            px(PILL_RADIUS),
            color,
            px(if pill.key { 1. } else { 0. }),
            border,
            BorderStyle::Solid,
        ));
        let Some(swatch) = pill.swatch.filter(|_| rows[row].contains(&range.start)) else {
            continue;
        };
        // The line around it is outside the color.
        let side = SWATCH_SIZE + 2.;
        window.paint_quad(quad(
            Bounds {
                origin: point(
                    snap(left + edges.start + PILL_INSET - 1.),
                    snap(middle - side / 2.),
                ),
                size: size(px(side), px(side)),
            },
            px(3.5),
            swatch,
            px(1.),
            ui.divider,
            BorderStyle::Solid,
        ));
    }
}

/// The rows of a line `len` bytes long, wrapped before each of `starts`.
fn rows(starts: impl Iterator<Item = usize>, len: usize) -> Vec<Range<usize>> {
    let mut rows = Vec::new();
    let mut start = 0;
    for next in starts.chain([len]) {
        rows.push(start..next);
        start = next;
    }
    rows
}

/// Where the backdrop of `pill` goes: a row and its left and right edges there. It reaches past the text
/// where the pill begins (`before`) and ends; a piece cut by the wrap ends with its row.
fn pieces(
    pill: &Range<usize>,
    rows: &[Range<usize>],
    before: f32,
    x: impl Fn(usize) -> f32,
) -> Vec<(usize, Range<f32>)> {
    rows.iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let start = pill.start.max(row.start);
            let end = pill.end.min(row.end);
            if start >= end {
                return None;
            }
            let origin = x(row.start);
            let before = if start == pill.start { before } else { 0. };
            let after = if end == pill.end { PILL_INSET } else { 0. };
            let left = (x(start) - origin - before).max(0.);
            Some((index, left..x(end) - origin + after))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Characters 10 wide.
    fn x(index: usize) -> f32 {
        index as f32 * 10.
    }

    #[test]
    fn a_pill_reaches_past_its_text() {
        let rows = rows([].into_iter(), 20);
        assert_eq!(pieces(&(4..9), &rows, 5., x), [(0, 35.0..95.)]);
        // With a color's swatch before the code.
        assert_eq!(pieces(&(4..9), &rows, 20., x), [(0, 20.0..95.)]);
        // Never past the start of the line.
        assert_eq!(pieces(&(0..3), &rows, 5., x), [(0, 0.0..35.)]);
    }

    #[test]
    fn a_wrapped_pill_is_open_where_it_is_cut() {
        let rows = rows([6, 12].into_iter(), 20);
        assert_eq!(rows, [0..6, 6..12, 12..20]);
        assert_eq!(
            pieces(&(4..14), &rows, 5., x),
            [(0, 35.0..60.), (1, 0.0..60.), (2, 0.0..25.)]
        );
        // On a row of its own, from that row's start.
        assert_eq!(pieces(&(7..9), &rows, 5., x), [(1, 5.0..35.)]);
    }
}
