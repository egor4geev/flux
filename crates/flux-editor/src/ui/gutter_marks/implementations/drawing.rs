use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, MouseButton, Pixels, Point, Window, div, point, px, size};

use crate::Editor;
use crate::api::{EditorEvent, GutterMark, GutterMarkState};
use crate::element::LayoutCache;
use flux_base::components as ui;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{Theme, UiColors};

/// The column between the numbers and the text.
const COLUMN: f32 = 24.;

const BUTTON: f32 = 20.;

const ICON: f32 = 12.;

/// The dot in the button's corner: how the run ended.
const DOT: f32 = 7.;

/// Between the button and its menu under it: the line itself stays in sight.
const MENU_GAP: f32 = 3.;

/// The width the marks take: the same with and without them, so that the text stays where it is. The
/// texts nothing is run from have no column: a message field, a preview, the sides of a diff.
pub(crate) fn column_width(editor: &Editor) -> Pixels {
    match editor.message.is_some() || editor.preview || editor.is_hosted() {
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
    if column_width(view) == px(0.) || view.behind {
        return Vec::new();
    }
    let shown: Vec<(usize, GutterMark)> = view
        .gutter_marks
        .iter()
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
            let mut button = button(editor, index, mark, side, below, ui);
            button.prepaint_as_root(point(left, top), size(side, side).into(), window, cx);
            button
        })
        .collect()
}

fn button(
    editor: &Entity<Editor>,
    index: usize,
    mark: GutterMark,
    side: Pixels,
    below: Point<Pixels>,
    ui: UiColors,
) -> AnyElement {
    let color = match mark.state {
        GutterMarkState::Plain | GutterMarkState::Passed => ui.success,
        GutterMarkState::Running => ui.accent,
        GutterMarkState::Failed => ui.error,
    };
    let editor = editor.downgrade();
    let ended = matches!(
        mark.state,
        GutterMarkState::Passed | GutterMarkState::Failed
    );
    let face = match mark.state {
        GutterMarkState::Running => ui::pulse_dot(("gutter-mark-running", index), 7., color),
        _ => icon(IconName::Play, color)
            .size(px(ICON))
            .into_any_element(),
    };
    div()
        .id(("gutter-mark", index))
        .relative()
        .size(side)
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_XS))
        .cursor_pointer()
        .hover(move |button| button.bg(ui.hover))
        .tooltip(ui::tooltip(mark.tooltip, None))
        // The press is the mark's, not the text's: the selection stays.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            let clicked = EditorEvent::GutterMarkClicked {
                index,
                position: below,
            };
            editor.update(cx, |_, cx| cx.emit(clicked)).ok();
        })
        .child(face)
        .when(ended, |button| {
            // Its edge is the code's background: it stands apart from the sign.
            button.child(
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
        .into_any_element()
}
