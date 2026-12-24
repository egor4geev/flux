//! The small parts of the form: a field's frame and label, what it says under it, a preset's badge.

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, Hsla, SharedString, div, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::icon;
use crate::base::theme::{self, UiColors};
use crate::project::model::new_project::{Badge, BadgeHue, Preset};

const FIELD_TEXT: f32 = 13.;
const FIELD_HEIGHT: f32 = 40.;
const BADGE: f32 = 29.;

/// The box of a field or of a choice, with the ring while the keyboard is in it. `id` keeps the ring.
pub(in crate::project::ui::new_project) fn framed(
    id: &'static str,
    focused: bool,
    ui: UiColors,
    content: impl IntoElement,
) -> impl IntoElement {
    let field = div()
        .w_full()
        .min_h(px(FIELD_HEIGHT))
        .flex()
        .items_center()
        .rounded(px(RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .child(content);
    ui::focus_field(field, id, focused, ui)
}

/// A field with its label, and what is said under it.
pub(in crate::project::ui::new_project) fn field(
    label: impl Into<SharedString>,
    note: Option<SharedString>,
    ui: UiColors,
) -> Div {
    div().w_full().flex().flex_col().gap(px(7.)).child(
        div()
            .flex()
            .items_baseline()
            .gap(px(6.))
            .text_size(px(FIELD_TEXT))
            .child(
                div()
                    .min_w_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label.into()),
            )
            .children(note.map(|note| {
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(note)
            })),
    )
}

/// The line under a field: what is wrong with it, or a hint.
pub(in crate::project::ui::new_project) fn line(
    error: Option<SharedString>,
    hint: Option<SharedString>,
    ui: UiColors,
) -> Option<Div> {
    let color = if error.is_some() {
        ui.error
    } else {
        ui.text_muted
    };
    let text = error.or(hint)?;
    Some(
        div()
            .w_full()
            .text_size(px(theme::TEXT_SM))
            .line_height(px(18.))
            .text_color(color)
            .child(text),
    )
}

/// The preset's tile: an icon or a few letters on a shade of their color.
pub(in crate::project::ui::new_project) fn badge(preset: &Preset, ui: UiColors) -> AnyElement {
    let color = hue(preset.hue, ui);
    let tile = div()
        .flex_none()
        .size(px(BADGE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_SM))
        .bg(UiColors::tint(color, 0.12));
    match preset.badge() {
        Badge::Icon(name) => tile.child(icon(name, color).size(px(17.))),
        Badge::Letters(letters) => tile
            .font_family(theme::code_font())
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(letters.to_string()),
    }
    .into_any_element()
}

fn hue(hue: BadgeHue, ui: UiColors) -> Hsla {
    match hue {
        BadgeHue::Accent => ui.accent_text,
        BadgeHue::Blue => ui.blue,
        BadgeHue::Green => ui.green,
        BadgeHue::Orange => ui.orange,
        BadgeHue::Teal => ui.teal,
        BadgeHue::Cyan => ui.cyan,
        BadgeHue::Amber => ui.amber,
    }
}
