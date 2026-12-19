use std::rc::Rc;
use std::time::Instant;

use gpui::{
    App, Bounds, CursorStyle, Element, ElementId, GlobalElementId, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, Pixels, Style, Window, fill, point, px, relative,
    size,
};

use crate::base::theme::{self, Theme, UiColors};
use crate::editor::model::scrollbar::{
    CARET_HEIGHT, FADE, HOLD, Kind, LaidMarks, LineMarks, MIN_MARK, RowScale, Thumb, laid_key,
    layout_marks, mark_quads, quad_bounds, thumb_alpha,
};
#[cfg(feature = "scenario")]
use crate::editor::ui::scrollbar::scenario_hover;
use crate::editor::ui::scrollbar::{
    BOTTOM_STRIP, BOTTOM_THUMB, FIELD_STRIP, FIELD_THUMB, Frame, Geometry, LANE_WIDTH,
    ScrollbarElement, THUMB_INSET, TRACK_MARGIN, change_marks, kind, line_marks_key, listen,
    overlay_scrollers, problem_and_match_marks, schedule_fade, source_key,
};

impl IntoElement for ScrollbarElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for ScrollbarElement {
    type RequestLayoutState = ();
    type PrepaintState = Option<Frame>;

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
    ) -> Option<Frame> {
        if bounds.size.height <= px(0.) || bounds.size.width <= px(0.) {
            return None;
        }
        let now = Instant::now();
        let ui = Theme::ui(cx);
        let always = !overlay_scrollers(cx);
        // The editor's element laid out the text before this one: its scroll is this frame's.
        let line_marks = self.editor.update(cx, |editor, _| {
            let scroll = editor.scroll;
            let state = &mut editor.scrollbar;
            if let Some(last) = state.last_scroll {
                if last.y != scroll.y {
                    state.shown_v = Some(now);
                }
                if last.x != scroll.x {
                    state.shown_h = Some(now);
                }
            }
            state.last_scroll = Some(scroll);
            if kind(editor) == Kind::Field {
                return None;
            }
            let key = source_key(editor);
            let cached = editor
                .scrollbar
                .marks
                .as_ref()
                .filter(|marks| marks.key == key);
            if cached.is_none() {
                let marks = Rc::new(problem_and_match_marks(editor));
                editor.scrollbar.marks = Some(LineMarks { key, marks });
            }
            editor
                .scrollbar
                .marks
                .as_ref()
                .map(|marks| marks.marks.clone())
        });

        let line_height = theme::LINE_HEIGHT;
        let viewport = f32::from(bounds.size.height);
        let editor = self.editor.read(cx);
        let kind = kind(editor);
        let scroll = editor.scroll;
        let (shown_v, shown_h) = (editor.scrollbar.shown_v, editor.scrollbar.shown_h);
        let rows = editor.wrap.row_count();
        let max_scroll = rows.saturating_sub(1) as f32 * line_height;

        // The lane, its track and the thumb along it.
        let lane = match kind {
            Kind::Document => Bounds::from_corners(
                point(bounds.right() - px(LANE_WIDTH), bounds.top()),
                bounds.bottom_right(),
            ),
            Kind::Field => Bounds::from_corners(
                point(bounds.right() - px(FIELD_STRIP), bounds.top()),
                bounds.bottom_right(),
            ),
        };
        let lane_left = f32::from(lane.left());
        let track_start = f32::from(lane.top()) + TRACK_MARGIN;
        let track_len = f32::from(lane.size.height) - 2. * TRACK_MARGIN;
        let vertical = Thumb::new(track_start, track_len, viewport, max_scroll, scroll.y);
        let (v_left, v_width) = match kind {
            Kind::Document => (lane_left + THUMB_INSET, LANE_WIDTH - 2. * THUMB_INSET),
            Kind::Field => (f32::from(bounds.right()) - FIELD_THUMB - 2., FIELD_THUMB),
        };

        // Marks: Git changes (or a host's blocks), problems and find results (kept by line), the
        // caret's line.
        let scale = RowScale::new(track_start, track_len, rows, line_height, viewport);
        let text = editor.document.text();
        let line_count = text.len_lines();
        let mut laid = None;
        let mut caret = None;
        // A lane too short for a mark has none.
        if let Some(line_marks) = line_marks.as_ref().filter(|_| track_len > MIN_MARK) {
            let changes = match &self.blocks {
                Some(blocks) => blocks.as_ref().clone(),
                None => change_marks(editor),
            };
            let key = laid_key(
                &changes,
                line_marks_key(editor),
                [rows, line_count],
                [track_start, track_len, viewport, lane_left],
                &ui,
            );
            laid = match &editor.scrollbar.laid {
                Some(known) if known.key == key => {
                    Some((key, known.marks.clone(), known.quads.clone(), true))
                }
                _ => {
                    let marks = layout_marks(
                        changes.iter().chain(line_marks.iter()),
                        line_count,
                        &editor.wrap,
                        &scale,
                    );
                    let quads = quad_bounds(&mark_quads(&marks, &ui), lane_left);
                    Some((key, Rc::new(marks), Rc::new(quads), false))
                }
            };
            // The caret's own row: in a wrapped line, the part it is on.
            let head = editor.document.selection().primary().head;
            let y = scale
                .y(editor.wrap.row_of(text, head))
                .min(track_start + track_len - CARET_HEIGHT);
            caret = Some(Bounds::new(
                point(px(lane_left + 0.5), px(y)),
                size(px(LANE_WIDTH - 1.), px(CARET_HEIGHT)),
            ));
        }
        let (pixel_marks, quads) = match &laid {
            Some((_, marks, quads, _)) => (marks.clone(), quads.clone()),
            None => (Rc::default(), Rc::default()),
        };

        // Sideways: the visible lines of the last frame, as the editor clamps its scroll.
        let bottom = (!editor.wrap.enabled())
            .then_some(editor.layout.as_ref())
            .flatten()
            .and_then(|layout| {
                let text_bounds = layout.text_bounds;
                let visible = f32::from(text_bounds.size.width) - theme::TEXT_PADDING * 2.;
                let widest = layout
                    .rows
                    .iter()
                    .map(|row| f32::from(row.right()))
                    .fold(0., f32::max);
                if widest <= visible && scroll.x <= 0. {
                    return None;
                }
                let max_scroll_x = (widest - visible / 2.).max(0.);
                let left = f32::from(text_bounds.left()) + TRACK_MARGIN;
                let right = f32::from(text_bounds.right()) - TRACK_MARGIN;
                let thumb = Thumb::new(left, right - left, visible, max_scroll_x, scroll.x)?;
                let strip = Bounds::from_corners(
                    point(text_bounds.left(), bounds.bottom() - px(BOTTOM_STRIP)),
                    point(text_bounds.right(), bounds.bottom()),
                );
                Some((strip, thumb))
            });

        if let Some((key, marks, quads, false)) = laid {
            self.editor.update(cx, |editor, _| {
                editor.scrollbar.laid = Some(LaidMarks { key, marks, quads });
            });
        }

        // How much the thumbs show; a redraw when they are due to fade, and while they fade.
        let alpha_v = thumb_alpha(always, shown_v, now);
        let alpha_h = thumb_alpha(always, shown_h, now);
        if !always {
            let fading = |shown: Option<Instant>| {
                shown.is_some_and(|shown| {
                    let since = now.saturating_duration_since(shown);
                    since > HOLD && since < HOLD + FADE
                })
            };
            if fading(shown_v) || fading(shown_h) {
                window.request_animation_frame();
            }
            let due = [shown_v, shown_h]
                .into_iter()
                .flatten()
                .map(|shown| shown + HOLD)
                .filter(|due| *due > now)
                .max();
            if let Some(due) = due {
                schedule_fade(&self.editor, due, cx);
            }
        }

        let behavior = match kind {
            Kind::Document => HitboxBehavior::BlockMouseExceptScroll,
            Kind::Field => HitboxBehavior::Normal,
        };
        let lane_hitbox = window.insert_hitbox(lane, behavior);
        let bottom = bottom.map(|(strip, thumb)| {
            let hitbox = window.insert_hitbox(strip, HitboxBehavior::Normal);
            (strip, hitbox, thumb)
        });

        #[cfg(feature = "scenario")]
        scenario_hover(&self.editor, &pixel_marks, lane, cx);

        Some(Frame {
            geometry: Rc::new(Geometry {
                kind,
                lane,
                lane_hitbox,
                vertical,
                v_left,
                v_width,
                bottom,
                marks: pixel_marks,
                page: (viewport - line_height).max(line_height),
            }),
            quads,
            caret,
            alpha_v,
            alpha_h,
        })
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        frame: &mut Option<Frame>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(frame) = frame.take() else {
            return;
        };
        let ui = Theme::ui(cx);
        let geometry = frame.geometry.clone();
        let (drag, over_v, over_h) = {
            let state = &self.editor.read(cx).scrollbar;
            (state.drag, state.over_v, state.over_h)
        };
        let lane_hovered = geometry.lane_hitbox.is_hovered(window) || over_v;
        let bottom_hovered = geometry
            .bottom
            .as_ref()
            .is_some_and(|(_, hitbox, _)| hitbox.is_hovered(window))
            || over_h;
        let dragging_v = drag.is_some_and(|drag| drag.vertical);
        let dragging_h = drag.is_some_and(|drag| !drag.vertical);

        // The track under the mouse, the marks, the caret's line.
        if geometry.kind == Kind::Document
            && (lane_hovered || dragging_v)
            && geometry.vertical.is_some()
        {
            window.paint_quad(fill(geometry.lane, UiColors::tint(ui.foreground, 0.04)));
        }
        for (bounds, color) in frame.quads.iter() {
            window.paint_quad(fill(*bounds, *color));
        }
        if let Some(caret) = frame.caret {
            window.paint_quad(fill(caret, UiColors::tint(ui.foreground, 0.55)));
        }

        // The thumbs, translucent over the marks.
        let thumb_color = |alpha: f32, hovered: bool, dragging: bool| {
            let strength = if dragging {
                0.38
            } else if hovered {
                0.3
            } else {
                0.2
            };
            UiColors::tint(ui.foreground, strength * alpha)
        };
        if let Some(thumb) = geometry.vertical {
            let alpha = if lane_hovered || dragging_v {
                1.
            } else {
                frame.alpha_v
            };
            if alpha > 0. {
                let bounds = Bounds::new(
                    point(px(geometry.v_left), px(thumb.start)),
                    size(px(geometry.v_width), px(thumb.len)),
                );
                window.paint_quad(
                    fill(bounds, thumb_color(alpha, lane_hovered, dragging_v))
                        .corner_radii(px(geometry.v_width / 2.)),
                );
            }
        }
        if let Some((strip, _, thumb)) = &geometry.bottom {
            let alpha = if bottom_hovered || dragging_h {
                1.
            } else {
                frame.alpha_h
            };
            if alpha > 0. {
                let top = strip.bottom() - px(BOTTOM_THUMB + 2.);
                let bounds = Bounds::new(
                    point(px(thumb.start), top),
                    size(px(thumb.len), px(BOTTOM_THUMB)),
                );
                window.paint_quad(
                    fill(bounds, thumb_color(alpha, bottom_hovered, dragging_h))
                        .corner_radii(px(BOTTOM_THUMB / 2.)),
                );
            }
        }

        if geometry.kind == Kind::Document {
            window.set_cursor_style(CursorStyle::Arrow, &geometry.lane_hitbox);
        }
        listen(&self.editor, geometry, window);
    }
}
