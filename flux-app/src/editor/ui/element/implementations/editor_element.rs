use std::time::Instant;

use flux_core::text::line_start;
use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    Hsla, InspectorElementId, IntoElement, LayoutId, Pixels, Style, TextRun, Window, fill, font,
    point, px, relative, size,
};

use crate::base::display::{display_line, display_range, row_spans, text_runs};
use crate::base::motion;
use crate::base::theme::{self, Theme};
use crate::editor::ui::blame;
use crate::editor::ui::element::{EditorElement, LayoutCache, LineRows, PrepaintState, RowLayout};
use crate::editor::wrap::WrapParams;
use crate::editor::{Autoscroll, Editor, Glide, diagnostics};

impl EditorElement {
    pub fn new(editor: Entity<Editor>) -> Self {
        Self { editor }
    }
}

impl IntoElement for EditorElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

/// The soft-wrap signs, as JetBrains IDEs draw them: before the wrap, and where the line goes on.
const WRAP_SIGN: &str = "\u{2936}";

const CONTINUATION_SIGN: &str = "\u{2937}";

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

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
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PrepaintState {
        let font = font(theme::code_font());
        let font_size = px(theme::FONT_SIZE);
        let line_height = px(theme::LINE_HEIGHT);
        let text_system = window.text_system().clone();
        let em = text_system
            .em_advance(text_system.resolve_font(&font), font_size)
            .unwrap_or(px(8.));

        // The text area: past the gutter (a commit message field has none), before the
        // scrollbar's lane.
        let (gutter_width, blame_width, text_bounds) = {
            let editor = self.editor.read(cx);
            let digits = editor.document.text().len_lines().to_string().len().max(3);
            let blame_width = blame::column_width(&editor.blame, em, window);
            let gutter_width = if editor.message.is_some() {
                px(0.)
            } else {
                em * (digits + 2) as f32 + blame_width
            };
            let text_bounds = Bounds::from_corners(
                point(bounds.left() + gutter_width, bounds.top()),
                point(
                    bounds.right() - crate::editor::scrollbar::lane_width(editor),
                    bounds.bottom(),
                ),
            );
            (gutter_width, blame_width, text_bounds)
        };

        // Soft wraps: the rows at this width, before anything is placed on them. The text ends a
        // character before the edge: room for the caret and the wrap sign.
        let settings = crate::base::settings::editor(cx);
        let params = WrapParams {
            width: f32::from(text_bounds.size.width) - theme::TEXT_PADDING - f32::from(em) * 1.5,
            space: f32::from(em),
            keep_indent: settings.soft_wrap_indent,
            extra_indent: settings.soft_wrap_extra_indent,
        };
        let visible_rows = (bounds.size.height / line_height).ceil() as usize + 1;
        let pending = self.editor.update(cx, |editor, cx| {
            crate::editor::wrap::update(
                editor,
                params,
                visible_rows,
                &text_system,
                &font,
                font_size,
                cx,
            );
            editor.wrap.pending()
        });
        // A long document still wrapping at a new width: more of it in the next frame.
        if pending {
            window.request_animation_frame();
        }

        let theme = Theme::get(cx);
        let ui = theme.ui;
        let editor = self.editor.read(cx);
        let text = editor.document.text().clone();
        let selection = editor.document.selection().clone();
        let marked_range = editor.marked_range.clone();
        let mut scroll = editor.scroll;
        let autoscroll = editor.autoscroll;
        let wrap = &editor.wrap;
        let wrapped = wrap.laid_out();

        let total_lines = text.len_lines();
        let total_rows = wrap.row_count();
        let height = f32::from(bounds.size.height);
        let lh = theme::LINE_HEIGHT;

        let primary = selection.primary();
        let head_line = text.char_to_line(primary.head);
        let head_column = primary.head - line_start(&text, head_line);
        let head_row = wrap.line_to_row(head_line) + wrap.row_in_line(head_line, head_column);

        // A glide (a jump on its way) counts from where the view is going; one that something else
        // interrupted (the wheel, the scrollbar, a host) is over.
        let max_scroll = (total_rows - 1) as f32 * lh;
        let shown = scroll.y.clamp(0., max_scroll);
        let glide = editor.glide.filter(|glide| glide.shown == scroll.y);
        let destination = glide.map_or(shown, |glide| glide.to.clamp(0., max_scroll));
        scroll.y = destination;

        // Vertical autoscroll: keep the cursor in the viewport with a margin of a few rows, and
        // when jumping to a match, put a row that is out of view in the middle.
        let top = head_row as f32 * lh;
        match autoscroll {
            Some(Autoscroll::Fit) => {
                let margin = (theme::SCROLL_MARGIN_LINES as f32 * lh)
                    .min((height - lh) / 2.)
                    .max(0.);
                if top - margin < scroll.y {
                    scroll.y = top - margin;
                } else if top + lh + margin > scroll.y + height {
                    scroll.y = top + lh + margin - height;
                }
            }
            Some(Autoscroll::Center) if top < scroll.y || top + lh > scroll.y + height => {
                scroll.y = top - (height - lh) / 2.;
            }
            // In the middle, but with a whole top row: the preview doesn't start with a clipped
            // row.
            Some(Autoscroll::Middle) => scroll.y = ((top - (height - lh) / 2.) / lh).round() * lh,
            Some(Autoscroll::Center) | None => {}
        }
        scroll.y = scroll.y.clamp(0., max_scroll);
        // A jump glides from what is on screen to its place; anything else that moved the view
        // (the caret, typing) takes it there at once; otherwise a glide goes on. Not on the first
        // frame: a file just opened shows its place at once.
        let jump = autoscroll.is_some()
            && editor.glide_next
            && editor.layout.is_some()
            && motion::enabled();
        let glide = Glide::next(
            glide,
            destination,
            scroll.y,
            jump,
            shown,
            height,
            Instant::now(),
        );
        if let Some(glide) = &glide {
            scroll.y = glide.shown.clamp(0., max_scroll);
            window.request_animation_frame();
        }

        let first_row = (scroll.y / lh).floor() as usize;
        let last_row = (first_row + (height / lh).ceil() as usize + 1).min(total_rows);
        let first_line = wrap.row_to_line(first_row);
        let last_line = (wrap.row_to_line(last_row.saturating_sub(1).max(first_row)) + 1)
            .min(total_lines)
            .max(first_line + 1);

        let run = |len: usize, color| TextRun {
            len,
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        // The rows on screen: highlighting of their lines in character columns → bytes of the
        // displayed text of each row.
        let highlights = editor
            .highlighter
            .highlight_lines(&text, first_line..last_line);
        let base = run(0, ui.foreground);
        // ⌃⌥W: the rewrapped text fades in.
        let rewrap_fade = editor
            .rewrapped
            .map(|since| motion::animate(since, motion::FADE, window))
            .filter(|value| *value < 1.);
        let mut rows = Vec::with_capacity(last_row.saturating_sub(first_row));
        let mut lines = Vec::with_capacity(last_line - first_line);
        let mut max_width = px(0.);
        for line in first_line..last_line {
            let spans = highlights
                .get(line - first_line)
                .map_or(&[][..], Vec::as_slice);
            let line_row = wrap.line_to_row(line);
            let count = wrap.line_rows(line);
            let mut entry = LineRows {
                row: line_row,
                count,
                first: rows.len(),
                shown: 0,
            };
            for index in 0..count {
                let row = line_row + index;
                if row < first_row || row >= last_row {
                    continue;
                }
                let span = wrap.row_span(&text, line, index);
                let (display, char_to_byte, mut runs) = if count == 1 {
                    let (display, char_to_byte) = display_line(&text, line);
                    let runs = text_runs(spans, &char_to_byte, &base, |h| theme.syntax_style(h));
                    (display, char_to_byte, runs)
                } else {
                    let (display, char_to_byte) =
                        display_range(&text, line, span.start, span.end, span.display as usize);
                    let spans = row_spans(spans, span.start, span.end);
                    let runs = text_runs(&spans, &char_to_byte, &base, |h| theme.syntax_style(h));
                    (display, char_to_byte, runs)
                };
                if let Some(fade) = rewrap_fade {
                    for run in &mut runs {
                        run.color = run.color.opacity(fade);
                    }
                }
                let shaped = text_system.shape_line(display.into(), font_size, &runs, None);
                max_width = max_width.max(shaped.width);
                rows.push(RowLayout {
                    line,
                    index,
                    start: span.start,
                    end: span.end,
                    wraps: span.wraps,
                    x: px(span.x),
                    shaped,
                    char_to_byte,
                });
                entry.shown += 1;
            }
            lines.push(entry);
        }

        // Horizontal autoscroll: after the rows are laid out, when the cursor's x is known. With
        // soft wraps the text fits the width: no horizontal scroll. A jump glides sideways as it
        // glides down (a long line's end), from what is on screen.
        let visible_width = f32::from(text_bounds.size.width) - theme::TEXT_PADDING * 2.;
        let mut glide_x = None;
        if wrapped {
            scroll.x = 0.;
        } else {
            let shown_x = scroll.x;
            let gliding_x = editor.glide_x.filter(|glide| glide.shown == scroll.x);
            let destination_x = gliding_x.map_or(scroll.x, |glide| glide.to);
            scroll.x = destination_x;
            let mut widest = f32::from(max_width);
            if autoscroll.is_some() {
                // The caret's line may not be on screen yet: a gliding jump starts a screen away.
                let x = match lines.get(head_line.wrapping_sub(first_line)) {
                    Some(entry) if entry.shown > 0 => {
                        Some(f32::from(rows[entry.first].x_for_column(head_column)))
                    }
                    _ if glide.is_some() => {
                        let (display, char_to_byte) = display_line(&text, head_line);
                        let runs = [run(display.len(), ui.foreground)];
                        let shaped = text_system.shape_line(display.into(), font_size, &runs, None);
                        widest = widest.max(f32::from(shaped.width));
                        let column = head_column.min(char_to_byte.len().saturating_sub(1));
                        char_to_byte
                            .get(column)
                            .map(|&byte| f32::from(shaped.x_for_index(byte)))
                    }
                    _ => None,
                };
                if let Some(x) = x {
                    let margin = f32::from(em) * 4.;
                    if x < scroll.x {
                        scroll.x = x - margin;
                    } else if x > scroll.x + visible_width - f32::from(em) {
                        scroll.x = x - visible_width + margin;
                    }
                }
            }
            // While a glide runs, the rows on screen may not reach as far as where it goes.
            let reach = gliding_x.map_or(0., |glide| glide.to.max(glide.from));
            let max_x = (widest - visible_width / 2.).max(0.).max(reach);
            scroll.x = scroll.x.clamp(0., max_x);
            glide_x = Glide::next(
                gliding_x,
                destination_x,
                scroll.x,
                jump,
                shown_x.clamp(0., max_x),
                visible_width,
                Instant::now(),
            );
            if let Some(glide) = &glide_x {
                scroll.x = glide.shown.clamp(0., max_x.max(glide.to));
                window.request_animation_frame();
            }
        }

        let layout = LayoutCache {
            text_bounds,
            line_height,
            origin: point(
                text_bounds.left() + px(theme::TEXT_PADDING - scroll.x),
                bounds.top() - px(scroll.y),
            ),
            first_line,
            first_row,
            rows,
            lines,
        };

        // The caret's line, all its rows.
        let current_line = (selection.len() == 1 && primary.is_empty() && editor.message.is_none())
            .then(|| {
                let top = layout.line_top(head_line);
                fill(
                    Bounds::from_corners(
                        point(bounds.left(), top),
                        point(bounds.right(), layout.line_bottom(head_line)),
                    ),
                    ui.current_line,
                )
            });

        let mut highlights = Vec::new();
        let newline_width = em * 0.5;
        // Quads for the range `from..to` over the rows on screen; a line break inside the range is
        // a "tail" past the end of the line.
        let mut range_quads = |from: usize, to: usize, color: Hsla| {
            for segment in layout.segments(&text, from, to, newline_width) {
                highlights.push(fill(
                    Bounds::from_corners(
                        point(segment.left, segment.top),
                        point(segment.right, segment.top + line_height),
                    ),
                    color,
                ));
            }
        };

        // What another program changed (a reload): tinted a moment, then fading, under the
        // matches and the selection.
        let reload_tint = editor
            .reload_tint
            .as_ref()
            .and_then(|(range, since)| Some((range, Editor::reload_tint_alpha(*since, window)?)));
        if let Some((range, alpha)) = &reload_tint {
            let len = text.len_chars();
            range_quads(
                range.start.min(len),
                range.end.min(len),
                ui.diff_modified_bg.opacity(*alpha),
            );
        }
        let reload_tint_over = editor.reload_tint.is_some() && reload_tint.is_none();

        // Search matches: only those that intersect the visible lines. The current match goes on
        // top of the selection (it is usually the selected one): otherwise the selection's blue
        // blends with its color.
        let search = &editor.search;
        let visible_start = line_start(&text, first_line);
        let visible_end = if last_line < total_lines {
            line_start(&text, last_line)
        } else {
            text.len_chars()
        };
        let first_match = search.matches.partition_point(|m| m.end <= visible_start);
        for (i, m) in search.matches.iter().enumerate().skip(first_match) {
            if m.start >= visible_end {
                break;
            }
            if search.active != Some(i) {
                range_quads(m.start, m.end, ui.search_match);
            }
        }
        for range in selection.iter().filter(|r| !r.is_empty()) {
            range_quads(range.from(), range.to(), ui.selection);
        }
        if let Some(m) = search.active.and_then(|i| search.matches.get(i)) {
            range_quads(m.start, m.end, ui.search_match_active);
        }
        if let Some(marked) = marked_range {
            for segment in layout.segments(&text, marked.start, marked.end, px(0.)) {
                highlights.push(fill(
                    Bounds::from_corners(
                        point(segment.left, segment.top + line_height - px(2.)),
                        point(segment.right, segment.top + line_height - px(1.)),
                    ),
                    ui.foreground,
                ));
            }
        }

        let cursors = selection
            .iter()
            .filter_map(|range| {
                let origin = layout.caret_point(&text, range.head)?;
                Some(fill(
                    Bounds::new(
                        point(origin.x - px(1.), origin.y),
                        size(px(2.), line_height),
                    ),
                    ui.cursor,
                ))
            })
            .collect();

        // Soft-wrap signs: on the caret's lines only, unless Settings → Editor shows them all
        // (JetBrains: "Only show soft-wrap indicators for the current line").
        let mut wrap_signs = Vec::new();
        if wrapped && editor.message.is_none() {
            let caret_lines: Vec<usize> = selection
                .iter()
                .map(|range| text.char_to_line(range.head.min(text.len_chars())))
                .collect();
            let shown = |line: usize| {
                !settings.soft_wrap_signs_current_line_only || caret_lines.contains(&line)
            };
            let sign = |sign: &'static str| {
                text_system.shape_line(sign.into(), font_size, &[run(sign.len(), ui.dim)], None)
            };
            let (end_sign, go_on_sign) = (sign(WRAP_SIGN), sign(CONTINUATION_SIGN));
            let gap = em * 0.2;
            for (index, row) in layout.rows.iter().enumerate() {
                if !shown(row.line) {
                    continue;
                }
                let top = layout.row_top(first_row + index);
                if row.wraps {
                    let x = layout.origin.x + row.right() + gap;
                    wrap_signs.push((end_sign.clone(), point(x, top)));
                }
                if row.index > 0 && row.x >= go_on_sign.width + gap {
                    let x = layout.origin.x + row.x - go_on_sign.width - gap;
                    wrap_signs.push((go_on_sign.clone(), point(x, top)));
                }
            }
        }

        let diagnostics =
            diagnostics::prepaint(&editor.diagnostics, &text, &layout, last_line, em, &ui);
        let gutter_bounds = Bounds::from_corners(
            bounds.origin,
            point(bounds.left() + gutter_width, bounds.bottom()),
        );
        let git = crate::editor::git_gutter::prepaint(
            &editor.git,
            &layout,
            last_line,
            gutter_bounds,
            em,
            &ui,
            window,
        );
        let blame_column = Bounds::new(bounds.origin, size(blame_width, bounds.size.height));
        let blame = blame::prepaint(&editor.blame, &layout, last_line, blame_column, &ui, window);
        let placeholder = editor
            .message
            .as_ref()
            .filter(|_| text.len_chars() == 0)
            .map(|placeholder| {
                let runs = [run(placeholder.len(), ui.dim)];
                let shaped = text_system.shape_line(placeholder.clone(), font_size, &runs, None);
                (shaped, layout.origin)
            });

        // Line numbers: on the first row of each line (its wrapped parts have none, as in
        // JetBrains IDEs).
        let gutter = if gutter_width > px(0.) {
            (first_line..last_line)
                .filter_map(|line| {
                    let rows = layout.line_rows(line)?;
                    if rows.row < first_row {
                        return None;
                    }
                    let number = (line + 1).to_string();
                    let color = match diagnostics.number_color(line) {
                        Some(color) => color,
                        None if line == head_line => ui.foreground,
                        None => ui.dim,
                    };
                    let runs = [run(number.len(), color)];
                    let shaped = text_system.shape_line(number.into(), font_size, &runs, None);
                    let x = bounds.left() + gutter_width - em - shaped.width;
                    Some((shaped, point(x, layout.row_top(rows.row))))
                })
                .collect()
        } else {
            Vec::new()
        };

        let decorations = self.editor.update(cx, |editor, _| {
            editor.scroll = scroll;
            editor.glide = glide.map(|glide| Glide {
                shown: scroll.y,
                ..glide
            });
            editor.glide_x = glide_x.map(|glide| Glide {
                shown: scroll.x,
                ..glide
            });
            editor.glide_next = false;
            editor.autoscroll = None;
            if reload_tint_over {
                editor.reload_tint = None;
            }
            if rewrap_fade.is_none() {
                editor.rewrapped = None;
            }
            editor.blame.column = (blame_width > px(0.)).then_some(blame_column);
            editor.frame_decorations.take()
        });
        let decorations = crate::editor::diff_view::prepaint_decorations(
            decorations.as_deref(),
            &text,
            &layout,
            last_line,
            bounds,
            &ui,
        );

        PrepaintState {
            layout: Some(layout),
            gutter,
            current_line,
            highlights,
            cursors,
            diagnostics,
            git,
            blame,
            decorations,
            placeholder,
            wrap_signs,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let editor = self.editor.read(cx);
        let focus_handle = editor.focus_handle.clone();
        // Cursors: only when focused and in the "visible" phase of the blink.
        let show_cursors = editor.cursor_visible && focus_handle.is_focused(window);
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );

        let layout = state
            .layout
            .take()
            .expect("prepaint always produces a layout");
        let line_height = layout.line_height;

        state.decorations.paint_lines(window);
        if let Some(quad) = state.current_line.take() {
            window.paint_quad(quad);
        }
        for (number, origin) in &state.gutter {
            number.paint(*origin, line_height, window, cx).ok();
        }
        state.git.paint(window);
        state.blame.paint(line_height, window, cx);

        let mask = ContentMask {
            bounds: layout.text_bounds,
        };
        window.with_content_mask(Some(mask), |window| {
            state.decorations.paint_words(window);
            if let Some((placeholder, origin)) = &state.placeholder {
                placeholder.paint(*origin, line_height, window, cx).ok();
            }
            for quad in state.highlights.drain(..) {
                window.paint_quad(quad);
            }
            for (index, row) in layout.rows.iter().enumerate() {
                let origin = point(
                    layout.origin.x + row.x,
                    layout.row_top(layout.first_row + index),
                );
                row.shaped.paint(origin, line_height, window, cx).ok();
            }
            for (sign, origin) in &state.wrap_signs {
                sign.paint(*origin, line_height, window, cx).ok();
            }
            state.diagnostics.paint_underlines(window);
            if show_cursors {
                for cursor in state.cursors.drain(..) {
                    window.paint_quad(cursor);
                }
            }
        });

        self.editor
            .update(cx, |editor, _| editor.layout = Some(layout));
    }
}
