//! What is chosen in a dialog: a check and one of several options, each with a line of explanation.

use gpui::prelude::*;
use gpui::{Div, ElementId, SharedString, Stateful, div, px};

use crate::components::{self as ui, CheckState};
use crate::theme::{self, UiColors};
use crate::ui::sheet::implementations::walking::stop;

/// The space around the text of a check's ring.
const RING_ROOM: f32 = 4.;

/// A checkbox with its label and, under it, what it means. The caller adds `on_click`; Tab stops at it.
pub fn check(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    hint: Option<SharedString>,
    on: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let mark = ui::checkbox("mark", CheckState::from_bool(on), ui);
    stop(line(id, mark, label.into(), hint, ui), ui)
}

/// One of several choices with its label and, under it, what it means. The caller adds `on_click` and moves the choice
/// with ↑ and ↓: Tab doesn't stop at the options.
pub fn option(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    hint: Option<SharedString>,
    selected: bool,
    ui: UiColors,
) -> Stateful<Div> {
    line(id, ui::radio("mark", selected, ui), label.into(), hint, ui)
}

fn line(
    id: impl Into<ElementId>,
    mark: Stateful<Div>,
    label: SharedString,
    hint: Option<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        // The ring goes around the text with a little room, and the text stays on the body's line.
        .mx(px(-RING_ROOM))
        .px(px(RING_ROOM))
        .flex()
        .items_start()
        .gap_2()
        .rounded(px(ui::RADIUS_XS))
        .cursor_pointer()
        .child(div().flex_none().pt(px(1.)).child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .line_height(px(18.))
                .child(label)
                .children(hint.map(|hint| {
                    div()
                        .pt(px(1.))
                        .text_size(px(theme::TEXT_SM))
                        .line_height(px(17.))
                        .text_color(ui.text_muted)
                        .child(hint)
                })),
        )
}
