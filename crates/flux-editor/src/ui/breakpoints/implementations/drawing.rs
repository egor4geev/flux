//! The signs before the numbers, and the line where the program stands.

use flux_base::components as ui;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Entity, HitboxBehavior, Pixels, Window, div, fill, point, px, size,
};

use crate::Editor;
use crate::element::LayoutCache;
use crate::ui::breakpoints::implementations::signs::{ghost, sign};
use crate::ui::breakpoints::implementations::slot::{PLACE, slot_bounds};
use crate::ui::breakpoints::implementations::values::value_pills;
use crate::ui::breakpoints::{DebugPaint, scale};
use crate::ui::element::gutter;

/// The background of the line where the program is, and of one that called it.
const TOP_LINE: f32 = 0.17;

const CALLER_LINE: f32 = 0.08;

const STRIPE: f32 = 2.;

/// The arrow of the line where the program stands, and over a breakpoint, in its corner.
const ARROW: f32 = 11.;

const SMALL_ARROW: f32 = 8.;

/// The calmer arrow of a frame that called the one the program is in.
const CALLER_ARROW: f32 = 0.6;

impl DebugPaint {
    /// Everything on the lines on the screen, `bounds` being the editor's.
    pub(in crate::ui) fn prepaint(
        editor: &Entity<Editor>,
        layout: &LayoutCache,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let ui = Theme::ui(cx);
        let view = editor.read(cx);
        let mut paint = Self::default();
        if view.preview || view.is_hosted() || view.message.is_some() {
            return paint;
        }
        paint.values = value_pills(view, layout, ui, window);
        if let Some(mark) = &view.debug.execution
            && layout.shown_lines().any(|line| line == mark.line)
        {
            let top = layout.line_top(mark.line);
            let height = layout.line_bottom(mark.line) - top;
            let line = Bounds::new(point(bounds.left(), top), size(bounds.size.width, height));
            let alpha = if mark.top { TOP_LINE } else { CALLER_LINE };
            paint.line = Some(fill(line, UiColors::tint(ui.amber, alpha)));
            if mark.top {
                let stripe = Bounds::new(line.origin, size(px(STRIPE), height));
                paint.stripe = Some(fill(stripe, ui.amber));
            }
        }
        let Some(slot) = slot_bounds(view, layout, gutter::em(window)) else {
            return paint;
        };
        paint.signs = signs(view, layout, ui);
        // A view behind another is a picture: the first press brings it forward.
        if !view.behind {
            paint.slot = Some(window.insert_hitbox(slot, HitboxBehavior::Normal));
        }
        let place = size(slot.size.width, layout.line_height);
        for (line, sign) in &mut paint.signs {
            let origin = point(slot.left(), layout.line_top(*line));
            sign.prepaint_as_root(origin, place.into(), window, cx);
        }
        paint
    }
}

/// The signs of the lines on screen, each with its line.
fn signs(editor: &Editor, layout: &LayoutCache, ui: UiColors) -> Vec<(usize, AnyElement)> {
    let debug = &editor.debug;
    let marks = debug.breakpoints.as_deref().unwrap_or_default();
    let shown = |line: usize| layout.shown_lines().any(|shown| shown == line);
    let first = marks.partition_point(|mark| mark.line < layout.first_line);
    let last = layout.shown_lines().last().unwrap_or(0);
    let scale = scale();
    let mut signs: Vec<(usize, AnyElement)> = marks[first..]
        .iter()
        .take_while(|mark| mark.line <= last)
        .filter(|mark| shown(mark.line))
        .map(|mark| {
            let place = place()
                .id(("breakpoint", mark.id as usize))
                .child(sign(mark.sign, mark.muted, scale, ui))
                .when(!editor.behind, |place| {
                    place.tooltip(ui::tooltip(mark.tooltip.clone(), None))
                });
            (mark.line, place.into_any_element())
        })
        .collect();
    let free = |line: usize| editor.breakpoint_at(line).is_none();
    if let Some(mark) = debug.execution.filter(|mark| shown(mark.line)) {
        let arrow = |size: f32, color| icon(IconName::Play, color).size(px(size * scale));
        let opacity = if mark.top { 1. } else { CALLER_ARROW };
        let place = match free(mark.line) {
            true => place().child(arrow(ARROW, ui.amber).opacity(opacity)),
            // The breakpoint stays: the arrow is in its corner, on the color of the code.
            false => place().child(
                div()
                    .absolute()
                    .right(px(0.))
                    .bottom(px(0.))
                    .size(px((SMALL_ARROW + 4.) * scale))
                    .rounded_full()
                    .bg(UiColors::tint(ui.editor, 1.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(arrow(SMALL_ARROW, ui.amber).opacity(opacity)),
            ),
        };
        signs.push((mark.line, place.into_any_element()));
    }
    let under = (debug.pointer)
        .and_then(|y| layout.line_at_y(y))
        .filter(|line| !editor.behind && free(*line))
        .filter(|line| debug.execution.is_none_or(|mark| mark.line != *line));
    if let Some(line) = under {
        signs.push((line, place().child(ghost(scale, ui)).into_any_element()));
    }
    signs
}

/// The place of a line's sign.
fn place() -> gpui::Div {
    div()
        .relative()
        .w(px(PLACE * scale()))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
}
