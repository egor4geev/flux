//! The markers: painting them, the area a click hits.

use flux_git::{Hunk, HunkKind};
use gpui::{
    Bounds, Context, HitboxBehavior, MouseDownEvent, PathBuilder, Pixels, Window, fill, point, px,
    size,
};

use crate::Editor;
use crate::element::LayoutCache;
use crate::ui::git_gutter::{GitState, GutterPaint, open_popup};
use flux_base::theme::UiColors;

/// A marker: its width, wider under the mouse; its right edge keeps this gap from the text area.
const MARKER_WIDTH: f32 = 3.;

const MARKER_HOVER_WIDTH: f32 = 5.;

const MARKER_GAP: f32 = 3.;

/// The deleted wedge: half its height and its depth.
const WEDGE_HALF: f32 = 4.;

const WEDGE_DEPTH: f32 = 5.;

/// The click area of a marker reaches this far left of the text area (over the line numbers'
/// padding), and a deleted wedge this far above and below its line boundary.
const HIT_LEFT: f32 = 12.;

const HIT_RIGHT: f32 = 2.;

const HIT_WEDGE: f32 = 5.;

/// The click area of a block's marker.
fn marker_area(hunk: &Hunk, layout: &LayoutCache, gutter_right: Pixels) -> Bounds<Pixels> {
    let top = layout.line_top(hunk.new.start as usize);
    let (top, bottom) = match hunk.kind() {
        HunkKind::Deleted => (top - px(HIT_WEDGE), top + px(HIT_WEDGE)),
        _ => (top, layout.bottom_before(hunk.new.end as usize)),
    };
    Bounds::from_corners(
        point(gutter_right - px(HIT_LEFT), top),
        point(gutter_right + px(HIT_RIGHT), bottom),
    )
}

/// Markers for the blocks that touch the visible lines, at the right edge of the gutter.
pub fn prepaint(
    state: &GitState,
    layout: &LayoutCache,
    last_line: usize,
    gutter: Bounds<Pixels>,
    _em: Pixels,
    ui: &UiColors,
    window: &mut Window,
) -> GutterPaint {
    let mut paint = GutterPaint::default();
    if gutter.size.width <= px(0.) || state.hunks.is_empty() {
        return paint;
    }
    let right = gutter.right() - px(MARKER_GAP);
    let mouse = window.mouse_position();
    let first = layout.first_line as u32;
    let last = last_line as u32;
    for hunk in &state.hunks {
        if hunk.new.end < first || hunk.new.start > last {
            continue;
        }
        let area = marker_area(hunk, layout, gutter.right());
        let hovered = gutter.contains(&mouse) && area.contains(&mouse);
        let top = layout.line_top(hunk.new.start as usize);
        match hunk.kind() {
            HunkKind::Deleted => {
                let (half, depth) = match hovered {
                    true => (WEDGE_HALF + 1.5, WEDGE_DEPTH + 2.),
                    false => (WEDGE_HALF, WEDGE_DEPTH),
                };
                let left = right - px(depth);
                let mut wedge = PathBuilder::fill();
                wedge.move_to(point(left, top - px(half)));
                wedge.line_to(point(right, top));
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
                    _ => ui.diff_modified,
                };
                paint.quads.push(fill(
                    Bounds::new(point(right - px(width), top), size(px(width), height)),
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
    let gutter_right = layout.text_bounds.left();
    let found = editor
        .git
        .hunks
        .iter()
        .position(|hunk| marker_area(hunk, layout, gutter_right).contains(&event.position));
    let Some(index) = found else {
        return false;
    };
    open_popup(editor, index, cx);
    true
}
