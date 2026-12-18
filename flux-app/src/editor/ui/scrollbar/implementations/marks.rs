//! The marks on the track: problems, matches, changes, blocks; laid out and cached.

use flux_core::text::line_start;
use gpui::{Bounds, Hsla, Pixels, point, px, size};

use crate::base::theme::UiColors;
use crate::editor::Editor;
use crate::editor::diagnostics::Severity;
use crate::editor::ui::scrollbar::{Column, Fnv, LineMark, MarkKind, PixelMark, REACH, RowScale};

/// The lane's columns (from its left edge), as IntelliJ's thin and wide stripes: Git changes along
/// the left side; problems across the rest, over find results — narrower, in its middle.
pub(in crate::editor::ui::scrollbar) const CHANGES: (f32, f32) = (1., 3.);

pub(in crate::editor::ui::scrollbar) const PROBLEMS: (f32, f32) = (5., 8.);

pub(in crate::editor::ui::scrollbar) const MATCHES: (f32, f32) = (6.5, 5.);

/// A mark is at least this tall (IntelliJ's minimal mark height).
pub(in crate::editor::ui::scrollbar) const MIN_MARK: f32 = 3.;

/// The caret's line across the lane.
pub(in crate::editor::ui::scrollbar) const CARET_HEIGHT: f32 = 2.;

/// Changes when anything the cached marks come from does: the text's size, the problems, the find
/// results. (Finding the lines of thousands of find results every frame would cost; this is a
/// pass over numbers.)
pub(in crate::editor::ui::scrollbar) fn source_key(editor: &Editor) -> u64 {
    let mut key = Fnv::default();
    let text = editor.document.text();
    key.add(text.len_chars());
    key.add(text.len_lines());
    for d in editor.diagnostics.iter() {
        key.add(d.range.start);
        key.add(d.range.end);
        key.add(d.severity as usize);
    }
    key.add(usize::MAX);
    for m in &editor.search.matches {
        key.add(m.start);
    }
    key.add(editor.search.active.unwrap_or(usize::MAX));
    key.0
}

/// The marks of problems (hints aren't drawn, as in the text) and find results (one per line, and
/// the current one).
pub(in crate::editor::ui::scrollbar) fn problem_and_match_marks(editor: &Editor) -> Vec<LineMark> {
    let text = editor.document.text();
    let len = text.len_chars();
    let line_of = |pos: usize| text.char_to_line(pos.min(len));
    let mut marks = Vec::new();
    for d in editor.diagnostics.iter() {
        if d.severity == Severity::Hint {
            continue;
        }
        let first = line_of(d.range.start);
        let last = line_of(d.range.end).max(first);
        marks.push(LineMark {
            kind: MarkKind::Problem(d.severity),
            lines: first..last + 1,
            target: d.range.start,
        });
    }
    let search = &editor.search;
    let mut previous = None;
    for (index, m) in search.matches.iter().enumerate() {
        let active = search.active == Some(index);
        let line = line_of(m.start);
        if previous == Some(line) && !active {
            continue;
        }
        previous = Some(line);
        marks.push(LineMark {
            kind: MarkKind::Match { active },
            lines: line..line + 1,
            target: m.start,
        });
    }
    marks
}

/// The Git changes of the document against HEAD, as its gutter shows them.
pub(in crate::editor::ui::scrollbar) fn change_marks(editor: &Editor) -> Vec<LineMark> {
    let text = editor.document.text();
    let last = text.len_lines().saturating_sub(1);
    editor
        .git
        .hunks
        .iter()
        .map(|hunk| {
            let lines = hunk.new.start as usize..hunk.new.end as usize;
            LineMark {
                kind: MarkKind::Change(hunk.kind()),
                target: line_start(text, lines.start.min(last)),
                lines,
            }
        })
        .collect()
}

/// A diff side's blocks and the places where the other side has lines this one doesn't.
pub(in crate::editor::ui::scrollbar) fn block_marks(
    decorations: &crate::editor::diff_view::Decorations,
    text: &flux_core::Rope,
) -> Vec<LineMark> {
    let last = text.len_lines().saturating_sub(1);
    let target = |line: usize| line_start(text, line.min(last));
    decorations
        .lines
        .iter()
        .map(|(lines, color)| LineMark {
            kind: MarkKind::Block(*color),
            lines: lines.clone(),
            target: target(lines.start),
        })
        .chain(
            decorations
                .boundaries
                .iter()
                .map(|&(line, color)| LineMark {
                    kind: MarkKind::Block(color),
                    lines: line..line,
                    target: target(line),
                }),
        )
        .collect()
}

/// The first row of `line` (of `line_count`); past the last line — the end of the rows.
fn first_row(line: usize, line_count: usize, wrap: &crate::editor::wrap::WrapMap) -> usize {
    if line >= line_count {
        wrap.row_count()
    } else {
        wrap.line_to_row(line)
    }
}

/// Lays out marks on the lane: a mark of one line is `MIN_MARK` tall at its row, one of several
/// lines reaches the row of its last line, a boundary is centered on its row; all stay within the
/// track. In the order of `marks`.
pub(in crate::editor::ui::scrollbar) fn layout_marks<'a>(
    marks: impl Iterator<Item = &'a LineMark>,
    line_count: usize,
    wrap: &crate::editor::wrap::WrapMap,
    scale: &RowScale,
) -> Vec<PixelMark> {
    let bottom_limit = scale.top + scale.len;
    marks
        .map(|mark| {
            let y = scale.y(first_row(mark.lines.start, line_count, wrap));
            let (mut top, mut bottom) = if mark.lines.is_empty() {
                (y - MIN_MARK / 2., y + MIN_MARK / 2.)
            } else {
                // Down to the last line's first row.
                let last = scale.y(first_row(mark.lines.end - 1, line_count, wrap));
                (y, last.max(y) + MIN_MARK)
            };
            if bottom > bottom_limit {
                let shift = bottom - bottom_limit;
                top -= shift;
                bottom -= shift;
            }
            if top < scale.top {
                let shift = scale.top - top;
                top += shift;
                bottom += shift;
            }
            PixelMark {
                kind: mark.kind,
                top,
                bottom,
                lines: mark.lines.clone(),
                target: mark.target,
            }
        })
        .collect()
}

/// The quads that draw the marks: in each column, marks of one color that touch become one; layers
/// in order (errors last, on top).
pub(in crate::editor::ui::scrollbar) fn mark_quads(
    marks: &[PixelMark],
    ui: &UiColors,
) -> Vec<(Column, u8, f32, f32, Hsla)> {
    let mut sorted: Vec<(Column, u8, f32, f32, Hsla)> = marks
        .iter()
        .filter_map(|mark| {
            let color = mark.kind.color(ui)?;
            Some((
                mark.kind.column(),
                mark.kind.layer(),
                mark.top,
                mark.bottom,
                color,
            ))
        })
        .collect();
    sorted.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
    let mut merged: Vec<(Column, u8, f32, f32, Hsla)> = Vec::with_capacity(sorted.len());
    for quad in sorted {
        match merged.last_mut() {
            Some(last)
                if last.0 == quad.0
                    && last.1 == quad.1
                    && last.4 == quad.4
                    && quad.2 <= last.3 + 0.5 =>
            {
                last.3 = last.3.max(quad.3);
            }
            _ => merged.push(quad),
        }
    }
    merged
}

/// The quads' rectangles: in their columns of the lane at `lane_left`.
pub(in crate::editor::ui::scrollbar) fn quad_bounds(
    quads: &[(Column, u8, f32, f32, Hsla)],
    lane_left: f32,
) -> Vec<(Bounds<Pixels>, Hsla)> {
    quads
        .iter()
        .map(|&(column, _, top, bottom, color)| {
            let (x, width) = column.span();
            let bounds = Bounds::new(
                point(px(lane_left + x), px(top)),
                size(px(width), px(bottom - top)),
            );
            (bounds, color)
        })
        .collect()
}

/// The key of the cached line marks (computed this frame).
pub(in crate::editor::ui::scrollbar) fn line_marks_key(editor: &Editor) -> u64 {
    editor.scrollbar.marks.as_ref().map_or(0, |marks| marks.key)
}

/// Changes when the laid out marks would: the changes, the other marks, the rows, the lane, the
/// colors.
pub(in crate::editor::ui::scrollbar) fn laid_key(
    changes: &[LineMark],
    marks: u64,
    counts: [usize; 2],
    geometry: [f32; 4],
    ui: &UiColors,
) -> u64 {
    let mut key = Fnv::default();
    key.add(marks as usize);
    for change in changes {
        key.add(change.lines.start);
        key.add(change.lines.end);
        key.add(match change.kind {
            MarkKind::Change(kind) => kind as usize,
            MarkKind::Block(color) => color_bits(color),
            _ => 0,
        });
    }
    for count in counts {
        key.add(count);
    }
    for value in geometry {
        key.add(value.to_bits() as usize);
    }
    for color in [
        ui.error,
        ui.warning,
        ui.info,
        ui.search_match_active,
        ui.diff_added,
        ui.diff_modified,
        ui.diff_deleted,
    ] {
        key.add(color_bits(color));
    }
    key.0
}

fn color_bits(color: Hsla) -> usize {
    let mut key = Fnv::default();
    for value in [color.h, color.s, color.l, color.a] {
        key.add(value.to_bits() as usize);
    }
    key.0 as usize
}

/// The marks within reach of `y` (on the lane), the nearest first; problems before find results
/// before changes at the same distance.
pub(in crate::editor::ui::scrollbar) fn marks_at(marks: &[PixelMark], y: f32) -> Vec<&PixelMark> {
    let distance = |mark: &PixelMark| {
        if y < mark.top {
            mark.top - y
        } else if y > mark.bottom {
            y - mark.bottom
        } else {
            0.
        }
    };
    let mut found: Vec<&PixelMark> = marks
        .iter()
        .filter(|mark| distance(mark) <= REACH)
        .collect();
    found.sort_by(|a, b| {
        distance(a)
            .total_cmp(&distance(b))
            .then(b.kind.column().cmp(&a.kind.column()))
            .then(b.kind.layer().cmp(&a.kind.layer()))
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::theme::Theme;
    use flux_git::HunkKind;
    use std::ops::Range;

    fn mark(kind: MarkKind, lines: Range<usize>) -> LineMark {
        LineMark {
            kind,
            target: lines.start,
            lines,
        }
    }

    fn wrap(lines: usize) -> crate::editor::wrap::WrapMap {
        let mut map = crate::editor::wrap::WrapMap::default();
        map.reset(&flux_core::Rope::from(
            "\n".repeat(lines.saturating_sub(1)).as_str(),
        ));
        map
    }

    const ERROR: MarkKind = MarkKind::Problem(Severity::Error);

    const WARNING: MarkKind = MarkKind::Problem(Severity::Warning);

    #[test]
    fn marks_are_three_pixels_at_least_and_stay_on_the_track() {
        let scale = RowScale::new(0., 100., 1000, 20., 100.);
        let map = wrap(1000);
        let marks = [
            mark(ERROR, 10..11),
            mark(WARNING, 100..300),
            mark(MarkKind::Change(HunkKind::Deleted), 500..500),
            mark(ERROR, 999..1000),
        ];
        let laid = layout_marks(marks.iter(), 1000, &map, &scale);
        // One line: MIN_MARK tall at its row.
        assert!((laid[0].bottom - laid[0].top - MIN_MARK).abs() < 1e-4);
        // Several lines: from the first to the last line's row.
        assert!((laid[1].top - scale.y(100)).abs() < 1e-4);
        assert!((laid[1].bottom - (scale.y(299) + MIN_MARK)).abs() < 1e-4);
        // A boundary: centered on its row.
        assert!(((laid[2].top + laid[2].bottom) / 2. - scale.y(500)).abs() < 1e-4);
        // The last line's mark doesn't hang past the end of the track.
        assert!(laid[3].bottom <= 100. + 1e-4);
        assert!((laid[3].bottom - laid[3].top - MIN_MARK).abs() < 1e-4);
    }

    #[test]
    fn touching_marks_of_one_color_merge_and_layers_keep_their_order() {
        let ui = Theme::flux_night().ui;
        let pixel = |kind: MarkKind, top: f32, bottom: f32| PixelMark {
            kind,
            top,
            bottom,
            lines: 0..1,
            target: 0,
        };
        let marks = [
            pixel(ERROR, 10., 13.),
            pixel(ERROR, 13., 16.),
            pixel(WARNING, 11., 14.),
            pixel(ERROR, 40., 43.),
            pixel(MarkKind::Match { active: false }, 10., 13.),
        ];
        let quads = mark_quads(&marks, &ui);
        let summary: Vec<(Column, u8, f32, f32)> = quads
            .iter()
            .map(|quad| (quad.0, quad.1, quad.2, quad.3))
            .collect();
        assert_eq!(
            summary,
            vec![
                (Column::Matches, 0, 10., 13.),
                (Column::Problems, 2, 11., 14.),
                (Column::Problems, 3, 10., 16.),
                (Column::Problems, 3, 40., 43.),
            ]
        );
    }

    #[test]
    fn the_nearest_marks_answer_a_click_problems_first() {
        let pixel = |kind: MarkKind, top: f32| PixelMark {
            kind,
            top,
            bottom: top + MIN_MARK,
            lines: 0..1,
            target: top as usize,
        };
        let marks = [
            pixel(MarkKind::Change(HunkKind::Added), 50.),
            pixel(WARNING, 50.),
            pixel(ERROR, 70.),
        ];
        let at = |y: f32| -> Vec<usize> { marks_at(&marks, y).iter().map(|m| m.target).collect() };
        // On the marks at 50: the warning before the change beside it.
        assert_eq!(at(51.), vec![50, 50]);
        assert_eq!(marks_at(&marks, 51.)[0].kind, WARNING);
        // Within reach below a mark, and no farther.
        assert_eq!(at(53. + REACH), vec![50, 50]);
        assert!(at(53. + REACH + 0.5).is_empty());
        assert_eq!(at(66.), vec![70]);
        // Between two: the nearer first.
        let close = [pixel(WARNING, 50.), pixel(ERROR, 60.)];
        let order =
            |y: f32| -> Vec<usize> { marks_at(&close, y).iter().map(|m| m.target).collect() };
        assert_eq!(order(56.), vec![50, 60]);
        assert_eq!(order(57.5), vec![60, 50]);
    }
}
