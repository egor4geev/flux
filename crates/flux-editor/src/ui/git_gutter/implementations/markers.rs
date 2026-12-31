//! The markers: painting them, the area a click hits.

use flux_git::{Hunk, HunkKind};
use gpui::{
    Bounds, Context, HitboxBehavior, MouseDownEvent, PathBuilder, Pixels, Window, fill, point, px,
    size,
};

use crate::Editor;
use crate::element::LayoutCache;
use crate::ui::breakpoints::stripe_room;
use crate::ui::git_gutter::{GutterPaint, open_popup};
use flux_base::theme::UiColors;

/// A marker at the left edge of the gutter: its width, wider under the mouse.
const MARKER_WIDTH: f32 = 3.;

const MARKER_HOVER_WIDTH: f32 = 5.;

/// The deleted wedge: half its height and its depth.
const WEDGE_HALF: f32 = 4.;

const WEDGE_DEPTH: f32 = 6.;

/// The click area of a marker reaches this far into the gutter, and a deleted wedge's this far above
/// and below its line boundary.
const HIT_WIDTH: f32 = 11.;

const HIT_WEDGE: f32 = 6.;

/// How far the click area reaches: with breakpoints beside the markers, no farther than up to them.
fn hit_width(editor: &Editor) -> Pixels {
    px(HIT_WIDTH).min(stripe_room(editor).unwrap_or(px(HIT_WIDTH)))
}

/// The click area of a block's marker, `width` wide.
fn marker_area(
    hunk: &Hunk,
    layout: &LayoutCache,
    gutter_left: Pixels,
    width: Pixels,
) -> Bounds<Pixels> {
    let top = layout.line_top(hunk.new.start as usize);
    let (top, bottom) = match hunk.kind() {
        HunkKind::Deleted => (top - px(HIT_WEDGE), top + px(HIT_WEDGE)),
        _ => (top, layout.bottom_before(hunk.new.end as usize)),
    };
    Bounds::from_corners(point(gutter_left, top), point(gutter_left + width, bottom))
}

/// Markers for the blocks that touch the visible lines, at the left edge of the gutter. A host (a
/// diff) shows the changes itself.
pub fn prepaint(
    editor: &Editor,
    layout: &LayoutCache,
    last_line: usize,
    gutter: Bounds<Pixels>,
    ui: &UiColors,
    window: &mut Window,
) -> GutterPaint {
    let state = &editor.git;
    let mut paint = GutterPaint::default();
    if editor.is_hosted() || gutter.size.width <= px(0.) || state.hunks.is_empty() {
        return paint;
    }
    let left = gutter.left();
    let width = hit_width(editor);
    let mouse = window.mouse_position();
    let first = layout.first_line as u32;
    let last = last_line as u32;
    for hunk in &state.hunks {
        if hunk.new.end < first || hunk.new.start > last {
            continue;
        }
        let area = marker_area(hunk, layout, left, width);
        let hovered = gutter.contains(&mouse) && area.contains(&mouse);
        let top = layout.line_top(hunk.new.start as usize);
        match hunk.kind() {
            HunkKind::Deleted => {
                let (half, depth) = match hovered {
                    true => (WEDGE_HALF + 1.5, WEDGE_DEPTH + 2.),
                    false => (WEDGE_HALF, WEDGE_DEPTH),
                };
                let mut wedge = PathBuilder::fill();
                wedge.move_to(point(left, top - px(half)));
                wedge.line_to(point(left + px(depth), top));
                wedge.line_to(point(left, top + px(half)));
                wedge.close();
                if let Ok(path) = wedge.build() {
                    paint.wedges.push((path, ui.diff_deleted));
                }
            }
            kind => {
                let width = match hovered {
                    true => MARKER_HOVER_WIDTH,
                    false => MARKER_WIDTH,
                };
                let height = layout.bottom_before(hunk.new.end as usize) - top;
                let color = match kind {
                    HunkKind::Added => ui.diff_added,
                    _ => ui.accent,
                };
                paint.quads.push(fill(
                    Bounds::new(point(left, top), size(px(width), height)),
                    color,
                ));
            }
        }
        if hovered {
            paint.hovered = Some(paint.areas.len());
        }
        paint
            .hitboxes
            .push(window.insert_hitbox(area, HitboxBehavior::Normal));
        paint.areas.push(area);
    }
    paint
}

/// A click in the gutter on a marker: shows its change. `true` — the click was taken.
pub fn mouse_down(
    editor: &mut Editor,
    event: &MouseDownEvent,
    _window: &mut Window,
    cx: &mut Context<Editor>,
) -> bool {
    let marked = editor.message.is_none() && !editor.is_hosted();
    if !marked || editor.git.hunks.is_empty() || event.click_count != 1 {
        return false;
    }
    let Some(layout) = &editor.layout else {
        return false;
    };
    let left = editor.git.gutter_left;
    let width = hit_width(editor);
    let found = editor
        .git
        .hunks
        .iter()
        .position(|hunk| marker_area(hunk, layout, left, width).contains(&event.position));
    let Some(index) = found else {
        return false;
    };
    open_popup(editor, index, cx);
    true
}
