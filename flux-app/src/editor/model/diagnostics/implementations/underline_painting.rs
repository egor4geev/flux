//! Painting the problems' underlines in a frame.

use std::cmp::Reverse;

use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use gpui::{Pixels, point, px};

use crate::base::theme::UiColors;
use crate::editor::element::LayoutCache;
use crate::editor::model::diagnostics::{Diagnostics, DiagnosticsPaint, Severity};

/// Wavy underline: the line thickness; the wave is three times as high.
pub(in crate::editor::model::diagnostics) const UNDERLINE_THICKNESS: f32 = 1.;

/// Lays out the diagnostics over the visible lines `layout.first_line..last_line`; `em` is the width
/// of a character (an empty range is underlined one character wide past the end of a line).
pub fn prepaint(
    diagnostics: &Diagnostics,
    text: &Rope,
    layout: &LayoutCache,
    last_line: usize,
    em: Pixels,
    ui: &UiColors,
) -> DiagnosticsPaint {
    let mut paint = DiagnosticsPaint::default();
    let first_line = layout.first_line;
    if diagnostics.items.is_empty() || last_line <= first_line {
        return paint;
    }
    let line_height = layout.line_height;
    let len = text.len_chars();
    // Character bounds of the visible lines: most diagnostics are outside them, and are skipped
    // by comparing positions, without looking up lines.
    let visible_start = line_start(text, first_line);
    let visible_end = if last_line < text.len_lines() {
        line_start(text, last_line)
    } else {
        len + 1
    };
    let mut worst: Vec<Option<Severity>> = vec![None; last_line - first_line];
    let mut underlines = Vec::new();
    for d in &diagnostics.items {
        if d.range.start >= visible_end {
            break;
        }
        if d.range.end < visible_start {
            continue;
        }
        let start_line = text.char_to_line(d.range.start.min(len));
        let Some(color) = d.severity.color(ui) else {
            continue;
        };
        if start_line >= first_line && start_line < last_line {
            let slot = &mut worst[start_line - first_line];
            *slot = Some(slot.map_or(d.severity, |s| s.min(d.severity)));
        }
        let wave = px(UNDERLINE_THICKNESS * 3.);
        let mut underline = |top: Pixels, left: Pixels, right: Pixels| {
            let top = top + line_height - wave - px(1.);
            underlines.push((d.severity, point(left, top), right - left, color));
        };
        let start = d.range.start.min(len);
        let end = d.range.end.min(len).max(start);
        let segments = layout.segments(text, start, end, px(0.));
        // An empty range, or one that covers only a line break: one character wide, where it
        // starts.
        if segments
            .iter()
            .all(|segment| segment.right - segment.left < px(2.))
        {
            let line = start_line;
            let Some(index) = layout.caret_row(text, start) else {
                continue;
            };
            let row = &layout.rows[index];
            let column = start - line_start(text, line);
            let left = row.x_for_column(column);
            let right = if column < line_len(text, line) && column < row.end {
                row.x_for_column(column + 1)
            } else {
                left + em
            };
            underline(
                layout.row_top(layout.first_row + index),
                layout.origin.x + left,
                layout.origin.x + right.max(left + px(2.)),
            );
            continue;
        }
        for segment in segments {
            underline(segment.top, segment.left, segment.right);
        }
    }
    underlines.sort_by_key(|&(severity, ..)| Reverse(severity));
    paint.underlines = underlines
        .into_iter()
        .map(|(_, origin, width, color)| (origin, width, color))
        .collect();
    paint.first_line = first_line;
    paint.numbers = worst
        .into_iter()
        .map(|severity| severity?.color(ui))
        .collect();
    paint
}
