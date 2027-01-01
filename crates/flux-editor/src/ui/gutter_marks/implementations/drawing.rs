use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, Entity, MouseButton, Pixels, Point, Window, div, point, px, size,
};

use crate::Editor;
use crate::api::{EditorEvent, GutterMark, GutterMarkState};
use crate::element::LayoutCache;
use flux_base::components as ui;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{Theme, UiColors};

/// The column between the numbers and the text.
pub(in crate::ui) const COLUMN: f32 = 24.;

const BUTTON: f32 = 20.;

const ICON: f32 = 12.;

/// The dot in the button's corner: how the run ended.
const DOT: f32 = 7.;

/// Between the button and its menu under it: the line itself stays in sight.
const MENU_GAP: f32 = 3.;

/// The width the marks take. A text that may have them has it all the time, so that it stays where
/// it is when they come and go; the others don't have it at all, nor do the sides of a diff.
pub(crate) fn column_width(editor: &Editor) -> Pixels {
    match editor.gutter_marks.is_none() || editor.preview || editor.is_hosted() {
        true => px(0.),
        false => px(COLUMN),
    }
}

/// The buttons of the lines on the screen, placed.
pub(crate) fn prepaint(
    editor: &Entity<Editor>,
    layout: &LayoutCache,
    last_line: usize,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let ui = Theme::ui(cx);
    let view = editor.read(cx);
    if column_width(view) == px(0.) {
        return Vec::new();
    }
    // A view behind another is a picture: the first press brings it forward.
    let behind = view.behind;
    let shown: Vec<(usize, GutterMark)> = (view.gutter_marks.iter().flatten())
        .enumerate()
        .filter(|(_, mark)| (layout.first_line..=last_line).contains(&mark.line))
        .map(|(index, mark)| (index, mark.clone()))
        .collect();
    let left = layout.text_bounds.left() - px((COLUMN + BUTTON) / 2.);
    let side = px(BUTTON.min(f32::from(layout.line_height)));
    shown
        .into_iter()
        .map(|(index, mark)| {
            let top = layout.line_top(mark.line) + (layout.line_height - side) / 2.;
            let below = point(left, top + side + px(MENU_GAP));
            let sign = sign(index, mark.state, side, ui);
            let mut mark = match behind {
                true => sign.into_any_element(),
                false => button(sign, editor, index, mark, below, ui),
            };
            mark.prepaint_as_root(point(left, top), size(side, side).into(), window, cx);
            mark
        })
        .collect()
}

/// What the mark looks like.
fn sign(index: usize, state: GutterMarkState, side: Pixels, ui: UiColors) -> Div {
    let color = match state {
        GutterMarkState::Plain | GutterMarkState::Passed => ui.success,
        GutterMarkState::Running => ui.accent,
        GutterMarkState::Failed => ui.error,
    };
    let ended = matches!(state, GutterMarkState::Passed | GutterMarkState::Failed);
    let face = match state {
        GutterMarkState::Running => ui::pulse_dot(("gutter-mark-running", index), 7., color),
        _ => icon(IconName::Play, color)
            .size(px(ICON))
            .into_any_element(),
    };
    div()
        .relative()
        .size(side)
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_XS))
        .child(face)
        .when(ended, |sign| {
            // Its edge is the code's background: it stands apart from the sign.
            sign.child(
                div()
                    .absolute()
                    .right(px(1.))
                    .bottom(px(1.))
                    .size(px(DOT))
                    .rounded_full()
                    .border(px(1.5))
                    .border_color(UiColors::tint(ui.editor, 1.))
                    .bg(color),
            )
        })
}

fn button(
    sign: Div,
    editor: &Entity<Editor>,
    index: usize,
    mark: GutterMark,
    below: Point<Pixels>,
    ui: UiColors,
) -> AnyElement {
    let left = editor.downgrade();
    let right = left.clone();
    let clicked = move || EditorEvent::GutterMarkClicked {
        index,
        position: below,
    };
    sign.id(("gutter-mark", index))
        .cursor_pointer()
        .hover(move |button| button.bg(ui.hover))
        .tooltip(ui::tooltip(mark.tooltip, None))
        // The press is the mark's, not the text's: the selection stays.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            left.update(cx, |_, cx| cx.emit(clicked())).ok();
        })
        // The same menu, and not the gutter's own: its press would take the focus from the menu.
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            right.update(cx, |_, cx| cx.emit(clicked())).ok();
        })
        .into_any_element()
}
