//! The tooltip of the marks under the mouse.

use std::ops::Range;

use flux_core::text::line_start;
use flux_git::HunkKind;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Corner, Entity, IntoElement, Pixels, Point, Window, anchored,
    deferred, div, point, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::popup::{self, POPUP_GAP, WINDOW_MARGIN};
use crate::base::theme::{self, Theme};
use crate::editor::Editor;
use crate::editor::diagnostics::Severity;
use crate::editor::ui::scrollbar::{Column, Hover, HoverItem, MarkKind, PixelMark, marks_at};
use crate::i18n::{tr, trf, trn};

/// At most this many problems in a tooltip.
const TOOLTIP_PROBLEMS: usize = 6;

const TOOLTIP_WIDTH: f32 = 420.;

/// What the marks within reach of `y` are: their problems (the most severe first), the number of
/// find results on their lines, their Git changes. `None` — no marks there.
pub(in crate::editor::ui::scrollbar) fn hover_at(
    editor: &Entity<Editor>,
    marks: &[PixelMark],
    lane_left: Pixels,
    y: f32,
    cx: &App,
) -> Option<Hover> {
    let found = marks_at(marks, y);
    if found.is_empty() {
        return None;
    }
    let editor = editor.read(cx);
    let text = editor.document.text();
    let line_count = text.len_lines();
    let char_range = |lines: Range<usize>| {
        let start = line_start(text, lines.start.min(line_count));
        let end = if lines.end >= line_count {
            text.len_chars() + 1
        } else {
            line_start(text, lines.end)
        };
        start..end
    };
    // The lines the marks of a column start on.
    let lines_of = |column: Column| {
        let starts = found
            .iter()
            .filter(|mark| mark.kind.column() == column)
            .map(|mark| mark.lines.start);
        let first = starts.clone().min()?;
        let last = starts.max()?;
        Some(first..last + 1)
    };
    let mut items = Vec::new();
    let mut more = 0;
    if let Some(lines) = lines_of(Column::Problems) {
        let range = char_range(lines);
        let mut problems: Vec<&crate::editor::diagnostics::Diagnostic> = editor
            .diagnostics
            .iter()
            .filter(|d| d.severity != Severity::Hint && range.contains(&d.range.start))
            .collect();
        problems.sort_by_key(|d| d.severity);
        more = problems.len().saturating_sub(TOOLTIP_PROBLEMS);
        items.extend(
            problems
                .into_iter()
                .take(TOOLTIP_PROBLEMS)
                .map(|d| HoverItem::Problem {
                    severity: d.severity,
                    message: d.message.clone(),
                    source: match (&d.source, &d.code) {
                        (Some(source), Some(code)) => Some(format!("{source}({code})")),
                        (Some(source), None) => Some(source.clone()),
                        (None, Some(code)) => Some(code.clone()),
                        (None, None) => None,
                    },
                }),
        );
    }
    if let Some(lines) = lines_of(Column::Matches) {
        let range = char_range(lines);
        let matches = &editor.search.matches;
        let from = matches.partition_point(|m| m.start < range.start);
        let to = matches.partition_point(|m| m.start < range.end);
        if to > from {
            items.push(HoverItem::Matches(to - from));
        }
    }
    for mark in &found {
        if let MarkKind::Change(kind) = mark.kind {
            let item = HoverItem::Change(kind, mark.lines.clone());
            if !items.contains(&item) {
                items.push(item);
            }
        }
    }
    if items.is_empty() {
        return None;
    }
    let top = found.iter().map(|mark| mark.top).fold(f32::MAX, f32::min);
    let bottom = found
        .iter()
        .map(|mark| mark.bottom)
        .fold(f32::MIN, f32::max);
    Some(Hover {
        y: px((top + bottom) / 2.),
        left: lane_left,
        items,
        more,
    })
}

/// The tooltip of the marks under the mouse: to the left of the lane, level with them (IntelliJ's
/// error stripe shows its hint there). It grows out of the mark under the mouse; moved to other
/// marks, it glides there and its rows fade in; gone, it fades out.
pub(in crate::editor::ui::scrollbar) fn marks_tooltip(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let open = editor
        .scrollbar
        .hover
        .clone()
        .filter(|_| editor.scrollbar.drag.is_none());
    // The lane doesn't scroll: the tooltip's place is the window's.
    let leaving = editor.scrollbar.tooltip_motion.frame(
        open.as_ref().map(|hover| (hover, f32::from(hover.y))),
        |a, b| a.items == b.items && a.more == b.more,
        window,
    );
    let mut elements = Vec::new();
    if let Some((hover, progress)) = leaving {
        let position = tooltip_position(&hover);
        let panel = tooltip_panel(&hover, 1., cx);
        let panel = crate::base::motion::inert(crate::base::motion::leaving_from(
            panel,
            progress,
            point(position.x, hover.y),
        ));
        // Its own ids: the tooltip of other marks may be shown beside it.
        elements.push(tooltip_overlay(
            position,
            div().id("scrollbar-marks-leaving").child(panel),
        ));
    }
    if let Some(hover) = open {
        let fade = editor.scrollbar.tooltip_motion.content(window);
        let offset = px(editor.scrollbar.tooltip_motion.offset(window));
        let position = tooltip_position(&hover);
        let position = point(position.x, position.y + offset);
        let panel = crate::base::motion::Appear::pop((1., 0.)).apply_from(
            "scrollbar-marks-pop",
            point(position.x, hover.y + offset),
            tooltip_panel(&hover, fade, cx),
        );
        elements.push(tooltip_overlay(position, panel));
    }
    elements
}

/// The tooltip's top right corner: left of the lane, its first row level with the marks.
fn tooltip_position(hover: &Hover) -> Point<Pixels> {
    point(hover.left - px(POPUP_GAP), hover.y - px(14.))
}

fn tooltip_overlay(position: Point<Pixels>, panel: impl IntoElement) -> AnyElement {
    deferred(
        anchored()
            .anchor(Corner::TopRight)
            .position(position)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(panel),
    )
    .with_priority(1)
    .into_any_element()
}

/// The tooltip's panel, its rows faded in to `fade` (0 → 1).
fn tooltip_panel(hover: &Hover, fade: f32, cx: &mut Context<Editor>) -> gpui::Div {
    let ui = Theme::ui(cx);
    let rows = hover.items.iter().map(|item| match item {
        HoverItem::Problem {
            severity,
            message,
            source,
        } => {
            let name = match severity {
                Severity::Error => IconName::Error,
                Severity::Warning => IconName::Warning,
                Severity::Info | Severity::Hint => IconName::Info,
            };
            let color = severity.color(&ui).unwrap_or(ui.dim);
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(icon(name, color).size(px(14.)).mt(px(2.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(message.clone())
                        .children(source.clone().map(|source| {
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.dim)
                                .child(source)
                        })),
                )
                .into_any_element()
        }
        HoverItem::Matches(count) => div()
            .flex()
            .items_center()
            .gap_2()
            .child(icon(IconName::Search, ui.text_muted).size(px(14.)))
            .child(trn(*count, "{n} result", "{n} results"))
            .into_any_element(),
        HoverItem::Change(kind, lines) => {
            let color = match kind {
                HunkKind::Added => ui.diff_added,
                HunkKind::Modified => ui.diff_modified,
                HunkKind::Deleted => ui.diff_deleted,
            };
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .w(px(3.))
                        .h(px(14.))
                        .mx(px(5.5))
                        .rounded(px(1.5))
                        .bg(color),
                )
                .child(change_text(*kind, lines))
                .into_any_element()
        }
    });
    let content = div()
        .max_w(px(TOOLTIP_WIDTH))
        .px_3()
        .py_2()
        .flex()
        .flex_col()
        .gap_1p5()
        .opacity(fade)
        .children(rows)
        .when(hover.more > 0, |content| {
            content.child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(trf("and {0} more", &[&hover.more])),
            )
        });
    popup::panel(ui).occlude().child(content)
}

/// "Added lines 3–5", "Lines deleted after line 7" — the lines from 1.
fn change_text(kind: HunkKind, lines: &Range<usize>) -> String {
    let first = lines.start + 1;
    let last = lines.end;
    match kind {
        HunkKind::Deleted if lines.start == 0 => tr("Lines deleted at the start").into(),
        HunkKind::Deleted => trf("Lines deleted after line {0}", &[&lines.start]),
        HunkKind::Added if last <= first => trf("Added line {0}", &[&first]),
        HunkKind::Added => trf("Added lines {0}–{1}", &[&first, &last]),
        HunkKind::Modified if last <= first => trf("Modified line {0}", &[&first]),
        HunkKind::Modified => trf("Modified lines {0}–{1}", &[&first, &last]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_texts_count_lines_from_one() {
        assert_eq!(change_text(HunkKind::Added, &(2..3)), "Added line 3");
        assert_eq!(
            change_text(HunkKind::Modified, &(2..5)),
            "Modified lines 3–5"
        );
        assert_eq!(
            change_text(HunkKind::Deleted, &(7..7)),
            "Lines deleted after line 7"
        );
        assert_eq!(
            change_text(HunkKind::Deleted, &(0..0)),
            "Lines deleted at the start"
        );
    }
}
