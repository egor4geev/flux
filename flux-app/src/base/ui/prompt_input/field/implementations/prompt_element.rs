use std::time::Instant;

use flux_core::Rope;
use gpui::{
    App, AvailableSpace, Bounds, ContentMask, Element, ElementId, ElementInputHandler,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Size, StrikethroughStyle,
    Style, TextAlign, TextRun, UnderlineStyle, Window, fill, font, point, px, relative, size,
};

use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::base::ui::prompt_input::field::{
    Geometry, LINE_HEIGHT, Look, PromptElement, PromptLayout, PromptPrepaint, Row, ShapedLine,
    Stretches, TEXT_SIZE,
};

const CURSOR_WIDTH: f32 = 2.;

/// A stretch of the text (characters or drawn columns) and how it looks.
type Stretch = (std::ops::Range<usize>, Look);

/// A logical line's text as drawn: tabs as spaces (one character for one, so the positions
/// stay), no line break.
fn display_text(line: &str) -> String {
    line.trim_end_matches(['\n', '\r']).replace('\t', " ")
}

/// The runs of a logical line's drawn text: its stretches' looks, and the IME composition
/// (`marked`, in the line's characters) underlined. `offsets` are the text's character → byte
/// offsets.
fn line_runs(
    display: &str,
    offsets: &[usize],
    looks: &[(std::ops::Range<usize>, Look)],
    marked: Option<std::ops::Range<usize>>,
    ui: &UiColors,
) -> Vec<TextRun> {
    let chars = offsets.len() - 1;
    // Where a run may change: the stretches' ends and the composition's.
    let mut cuts = vec![0, chars];
    for (range, _) in looks {
        cuts.extend([range.start.min(chars), range.end.min(chars)]);
    }
    if let Some(marked) = &marked {
        cuts.extend([marked.start.min(chars), marked.end.min(chars)]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut runs = Vec::with_capacity(cuts.len());
    let mut next = 0;
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        while looks.get(next).is_some_and(|(range, _)| range.end <= from) {
            next += 1;
        }
        let look = looks
            .get(next)
            .filter(|(range, _)| range.start <= from)
            .map(|(_, look)| *look)
            .unwrap_or_default();
        let underline = marked
            .as_ref()
            .is_some_and(|marked| marked.start <= from && to <= marked.end);
        runs.push(styled_run(offsets[to] - offsets[from], look, underline, ui));
    }
    if runs.is_empty() {
        runs.push(styled_run(display.len(), Look::default(), false, ui));
    }
    runs
}

/// A run of `len` bytes that looks so.
fn styled_run(len: usize, look: Look, underline: bool, ui: &UiColors) -> TextRun {
    let mut run_font = font(if look.code {
        theme::code_font()
    } else {
        theme::UI_FONT
    });
    if look.bold {
        run_font.weight = gpui::FontWeight::SEMIBOLD;
    }
    if look.italic {
        run_font.style = gpui::FontStyle::Italic;
    }
    let color = if look.link {
        ui.accent_text
    } else {
        ui.foreground
    };
    TextRun {
        len,
        font: run_font,
        color,
        background_color: if look.spoiler {
            Some(UiColors::tint(ui.text_muted, 0.25))
        } else if look.code {
            Some(UiColors::tint(ui.foreground, 0.08))
        } else {
            None
        },
        underline: (underline || look.link).then_some(UnderlineStyle {
            thickness: px(1.),
            color: Some(color),
            wavy: false,
        }),
        strikethrough: look.strikethrough.then_some(StrikethroughStyle {
            thickness: px(1.),
            color: Some(color),
        }),
    }
}

/// Character → byte offsets of `text`, one more than characters.
fn char_to_byte(text: &str) -> Vec<usize> {
    let mut offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    offsets.push(text.len());
    offsets
}

/// A logical line as drawn: the styling's line (its marks left out), or the plain text's.
pub(in crate::base::ui::prompt_input::field) fn drawn<'a>(
    text: &Rope,
    index: usize,
    styled: Option<&'a Stretches>,
    plain: &'a mut String,
) -> (&'a str, &'a [usize], &'a [Stretch]) {
    match styled.and_then(|styled| styled.lines.get(index)) {
        Some(line) => (&line.display, &line.columns, &line.looks),
        None => {
            *plain = display_text(&text.line(index).to_string());
            (plain.as_str(), &[], &[])
        }
    }
}

/// Shapes the text for `wrap_width`: the lines to paint and the rows' geometry. `styled` — the
/// parent's stretches for this text.
#[allow(clippy::too_many_arguments)]
fn shape(
    text: &Rope,
    styled: Option<&Stretches>,
    marked: Option<&std::ops::Range<usize>>,
    wrap_width: Pixels,
    ui: &UiColors,
    font_size: Pixels,
    line_height: Pixels,
    window: &mut Window,
) -> (Vec<ShapedLine>, Geometry) {
    let text_system = window.text_system().clone();
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let line_count = text.len_lines();
    let mut plain = String::new();
    for index in 0..line_count {
        let start = text.line_to_char(index);
        let (display, columns, looks) = drawn(text, index, styled, &mut plain);
        let offsets = char_to_byte(display);
        let chars = offsets.len() - 1;
        // The line's positions: its drawn columns, and back (a hidden mark's positions draw at
        // the shown character after it).
        let len = columns.len().checked_sub(1).unwrap_or(chars);
        let column = |pos: usize| columns.get(pos).copied().unwrap_or(pos.min(chars));
        let position = |column: usize| match columns {
            [] => column,
            columns => columns.partition_point(|&at| at < column),
        };
        // The IME composition is underlined.
        let marked = marked
            .filter(|_| !display.is_empty())
            .map(|marked| {
                column(marked.start.saturating_sub(start).min(len))
                    ..column(marked.end.saturating_sub(start).min(len))
            })
            .filter(|marked| !marked.is_empty());
        let runs = line_runs(display, &offsets, looks, marked, ui);
        let wrapped = text_system
            .shape_text(
                display.to_string().into(),
                font_size,
                &runs,
                Some(wrap_width),
                None,
            )
            .ok()
            .and_then(|lines| lines.into_iter().next())
            .unwrap_or_default();
        let top = line_height * rows.len() as f32;
        // The rows' byte starts: the line's start and every soft wrap.
        let unwrapped = &wrapped.unwrapped_layout;
        let mut starts = vec![0];
        for boundary in wrapped.wrap_boundaries() {
            if let Some(glyph) = unwrapped
                .runs
                .get(boundary.run_ix)
                .and_then(|run| run.glyphs.get(boundary.glyph_ix))
            {
                starts.push(glyph.index);
            }
        }
        let byte_to_char = |byte: usize| offsets.partition_point(|&offset| offset < byte);
        for (row, &row_start) in starts.iter().enumerate() {
            let first = position(byte_to_char(row_start));
            let last = match starts.get(row + 1) {
                Some(&next) => position(byte_to_char(next)),
                None => len,
            };
            let origin = unwrapped.x_for_index(row_start);
            let xs = (first..=last)
                .map(|pos| unwrapped.x_for_index(offsets[column(pos)]) - origin)
                .collect();
            let wraps = row + 1 < starts.len();
            rows.push(Row {
                start: start + first,
                end: start + last,
                xs,
                newline: !wraps && index + 1 < line_count,
                wraps,
            });
        }
        lines.push(ShapedLine { wrapped, top });
    }
    (lines, Geometry { rows, line_height })
}

/// The number of rows the text takes at `wrap_width` (the field's height), styled as drawn.
fn count_rows(
    text: &Rope,
    styled: Option<&Stretches>,
    wrap_width: Pixels,
    ui: &UiColors,
    window: &mut Window,
) -> usize {
    let text_system = window.text_system().clone();
    let mut rows = 0;
    let mut plain = String::new();
    for index in 0..text.len_lines() {
        let (display, _, looks) = drawn(text, index, styled, &mut plain);
        let runs = line_runs(display, &char_to_byte(display), looks, None, ui);
        let wrapped = text_system
            .shape_text(
                display.to_string().into(),
                px(TEXT_SIZE),
                &runs,
                Some(wrap_width),
                None,
            )
            .ok()
            .and_then(|lines| lines.into_iter().next());
        rows += wrapped.map_or(1, |line| line.wrap_boundaries().len() + 1);
    }
    rows.max(1)
}

// --- The element ---

/// The field's height after `elapsed` of a glide started from `from` toward `to`
/// ([`motion::SMOOTH`]).
fn glided_at(from: Pixels, to: Pixels, elapsed: std::time::Duration) -> Pixels {
    let (t, done) = motion::SMOOTH.at(elapsed);
    if done { to } else { from + (to - from) * t }
}

impl IntoElement for PromptElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for PromptElement {
    type RequestLayoutState = ();
    type PrepaintState = PromptPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        _cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let now = Instant::now();
        let input = self.input.clone();
        let layout = window.request_measured_layout(style, move |known, available, window, cx| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let (text, styled, max_rows, glide) = {
                let input = input.read(cx);
                (
                    input.document.text().clone(),
                    input.styled.clone(),
                    input.max_rows,
                    input.height_glide,
                )
            };
            let ui = Theme::ui(cx);
            let rows = match width {
                Some(width) => count_rows(
                    &text,
                    styled.as_deref(),
                    width - px(CURSOR_WIDTH),
                    &ui,
                    window,
                ),
                None => text.len_lines(),
            };
            let height = px(LINE_HEIGHT) * rows.clamp(1, max_rows) as f32;
            Size {
                width: width.unwrap_or(px(0.)),
                height: glide.map_or(height, |(from, since)| {
                    glided_at(from, height, now.saturating_duration_since(since))
                }),
            }
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PromptPrepaint {
        let ui = Theme::ui(cx);
        let input = self.input.read(cx);
        let text = input.document.text().clone();
        let styled = input.styled.clone();
        let primary = input.document.selection().primary();
        let marked = input.marked_range.clone();
        let focused = input.focus_handle.is_focused(window);
        let placeholder_text = input.placeholder.clone();
        let line_height = input.line_height();
        let mut scroll_y = input.scroll_y;
        let autoscroll = input.autoscroll;
        let font_size = px(TEXT_SIZE);
        let wrap_width = (bounds.size.width - px(CURSOR_WIDTH)).max(px(1.));

        let (lines, geometry) = shape(
            &text,
            styled.as_deref(),
            marked.as_ref(),
            wrap_width,
            &ui,
            font_size,
            line_height,
            window,
        );
        let placeholder = (text.len_chars() == 0 && !placeholder_text.is_empty())
            .then(|| {
                let runs = [TextRun {
                    len: placeholder_text.len(),
                    font: font(theme::UI_FONT),
                    color: ui.dim,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }];
                window
                    .text_system()
                    .shape_text(
                        placeholder_text,
                        font_size,
                        &runs,
                        Some(wrap_width),
                        Some(1),
                    )
                    .ok()
                    .and_then(|lines| lines.into_iter().next())
            })
            .flatten();

        // The caret stays in view; the scroll never goes past the text.
        let caret = geometry.caret(primary.head);
        let visible = bounds.size.height;
        if autoscroll {
            if caret.y < scroll_y {
                scroll_y = caret.y;
            }
            if caret.y + line_height > scroll_y + visible {
                scroll_y = caret.y + line_height - visible;
            }
        }
        scroll_y = scroll_y.clamp(px(0.), (geometry.height() - visible).max(px(0.)));
        let origin = point(bounds.left(), bounds.top() - scroll_y);

        let selection = geometry
            .selection_rects(primary.from(), primary.to())
            .into_iter()
            .map(|rect| fill(Bounds::new(origin + rect.origin, rect.size), ui.selection))
            .collect();
        let cursor = focused.then(|| {
            fill(
                Bounds::new(origin + caret, size(px(CURSOR_WIDTH), line_height)),
                ui.cursor,
            )
        });
        let gliding = self.input.update(cx, |input, _| {
            input.scroll_y = scroll_y;
            input.autoscroll = false;
            input.drawn_height = bounds.size.height;
            // The glide is over, or the rows didn't change: no more frames.
            let rest = geometry
                .height()
                .clamp(line_height, line_height * input.max_rows as f32);
            input.height_glide.take_if(|(_, since)| {
                (bounds.size.height - rest).abs() < px(0.5)
                    || !motion::running(*since, motion::SMOOTH)
            });
            input.height_glide.is_some()
        });
        if gliding {
            window.request_animation_frame();
        }
        PromptPrepaint {
            lines,
            geometry,
            placeholder,
            origin,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut PromptPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let line_height = state.geometry.line_height;
        let origin = state.origin;
        // Lines out of view aren't drawn.
        let shown: Vec<&ShapedLine> = state
            .lines
            .iter()
            .filter(|line| {
                let top = origin.y + line.top;
                let rows = line.wrapped.wrap_boundaries().len() + 1;
                top <= bounds.bottom() && top + line_height * (rows as f32) >= bounds.top()
            })
            .collect();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            // The styled text's backgrounds (code, a spoiler's veil) under the selection.
            if state.placeholder.is_none() {
                for line in &shown {
                    let at = point(origin.x, origin.y + line.top);
                    line.wrapped
                        .paint_background(at, line_height, TextAlign::Left, None, window, cx)
                        .ok();
                }
            }
            for quad in state.selection.drain(..) {
                window.paint_quad(quad);
            }
            match &state.placeholder {
                Some(placeholder) => {
                    placeholder
                        .paint(
                            bounds.origin,
                            line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        )
                        .ok();
                }
                None => {
                    for line in &shown {
                        let at = point(origin.x, origin.y + line.top);
                        line.wrapped
                            .paint(at, line_height, TextAlign::Left, None, window, cx)
                            .ok();
                    }
                }
            }
            if let Some(cursor) = state.cursor.take() {
                window.paint_quad(cursor);
            }
        });
        let geometry = std::mem::replace(
            &mut state.geometry,
            Geometry {
                rows: Vec::new(),
                line_height,
            },
        );
        self.input.update(cx, |input, _| {
            input.layout = Some(PromptLayout {
                geometry,
                origin,
                bounds,
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::ui::prompt_input::field::{is_only_breaks, normalize};

    #[test]
    fn text_is_drawn_without_breaks_and_tabs_keep_positions() {
        assert_eq!(display_text("a\tb\n"), "a b");
        assert_eq!(display_text("x\r\n"), "x");
        assert_eq!(char_to_byte("aж"), vec![0, 1, 3]);
        assert_eq!(normalize("a\r\nb\rc"), "a\nb\nc");
        assert!(is_only_breaks("\n") && is_only_breaks("\t") && !is_only_breaks("a\n"));
    }
}
