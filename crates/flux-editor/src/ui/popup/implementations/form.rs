//! A form of one field at the caret: go to line, rename.

use gpui::prelude::*;
use gpui::{AnyElement, Div, Entity, SharedString, div, px};

use crate::ui::popup::{card, note};
use flux_base::components::RADIUS_SM;
use flux_base::icons::{IconName, icon};
use flux_base::input::TextInput;
use flux_base::theme::UiColors;

const FORM_WIDTH: f32 = 340.;

/// The form's height with a note of one line: which side of the line it goes to.
pub const FORM_HEIGHT: f32 = 75.;

/// From the left edge of a card to the text in its field: the card's border and padding, the
/// field's ring and padding.
pub const FIELD_TEXT_INSET: f32 = 1. + 5. + 2. + 8.;

/// The field of a card: it has the keyboard as long as the card is open, so its ring is always
/// there. The input in it draws no frame ([`TextInput::borderless`]).
pub(in crate::ui) fn field(input: &Entity<TextInput>, ui: UiColors) -> Div {
    div()
        .flex_none()
        .w_full()
        .h(px(32.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(RADIUS_SM))
        .bg(ui.hover)
        .border_2()
        .border_color(ui.accent)
        .child(div().flex_1().min_w_0().child(input.clone()))
}

/// The form: the field, and under it what the answer means — or, in red, why it doesn't do.
pub(in crate::ui) fn form(
    input: &Entity<TextInput>,
    text: Result<SharedString, SharedString>,
    ui: UiColors,
) -> Div {
    let (text, mark): (SharedString, Option<AnyElement>) = match text {
        Ok(text) => (text, None),
        Err(error) => {
            let mark = icon(IconName::Warning, ui.error)
                .size(px(13.))
                .mt(px(2.))
                .flex_none();
            (error, Some(mark.into_any_element()))
        }
    };
    let failed = mark.is_some();
    card(ui)
        .w(px(FORM_WIDTH))
        .child(field(input, ui).mb(px(4.)))
        .child(
            note(ui)
                .flex()
                .items_start()
                .gap_1p5()
                .when(failed, |note| note.text_color(ui.error))
                .children(mark)
                .child(div().flex_1().min_w_0().child(text)),
        )
}
