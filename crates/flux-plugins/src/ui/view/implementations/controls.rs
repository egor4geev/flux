use flux_plugin::api::ui::{BadgeSpec, Tone};
use gpui::prelude::*;
use gpui::{
    CursorStyle, ElementId, FontWeight, IntoElement, MouseButton, SharedString, TextRun, Window,
    div, px,
};

use crate::base::components::{self as ui, GAP, RADIUS_SM};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, UiColors};
use crate::model::view::{fit_widths, single_line};
use crate::ui::view::{CHEVRON_WIDTH, DraggedEdge, tone_color};

const ROW_PADDING: f32 = 6.;

const INDENT: f32 = 14.;

const RESIZE_HANDLE_WIDTH: f32 = GAP;

/// A tag's text and its padding (`ui::badge`: `px_1p5`).
const TAG_TEXT_SIZE: f32 = theme::TEXT_XS;

const TAG_PADDING: f32 = 12.;

/// Width handle in the gap to the left of the island: an accent line on hover and while dragged,
/// fading in and out (an id keeps the fade). Its middle is `center` past the edge
/// (`ui::resize_handle_center`): in the gap between islands, or on the line between Flat panels
/// (part 10.4).
pub(in crate::ui::view) fn resize_handle(
    resizing: bool,
    center: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .id("plugin-view-resize")
        .group("plugin-view-resize")
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(-(center + RESIZE_HANDLE_WIDTH / 2.)))
        .w(px(RESIZE_HANDLE_WIDTH))
        .py(px(ui::RADIUS_LG))
        .flex()
        .justify_center()
        .cursor(CursorStyle::ResizeLeftRight)
        .on_mouse_down(MouseButton::Left, ui::keep_focus)
        .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge))
        .child(
            div()
                .id("plugin-view-resize-line")
                .w(px(2.))
                .h_full()
                .rounded(px(1.))
                .bg(ui.focus_border)
                .opacity(if resizing { 1. } else { 0. })
                .group_hover("plugin-view-resize", |style| style.opacity(1.)),
        )
}

/// The text of the middle of an empty view or tree.
pub(in crate::ui::view) fn empty_state(
    text: impl Into<SharedString>,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .size_full()
        .p_4()
        .flex()
        .items_center()
        .justify_center()
        .text_center()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text.into())
}

/// Nesting indent with thin guides, as in the file tree.
pub(in crate::ui::view) fn indent_guides(depth: usize, ui: UiColors) -> impl IntoElement {
    div()
        .flex_none()
        .h_full()
        .pl(px(ROW_PADDING))
        .flex()
        .children((0..depth).map(move |_| {
            div()
                .flex_none()
                .w(px(INDENT))
                .h_full()
                .pl(px(CHEVRON_WIDTH / 2. - 0.5))
                .child(div().w(px(1.)).h_full().bg(ui.divider))
        }))
}

/// A selected row's colors — the backdrop of the focused list's selection or the inactive one's,
/// with `border` a card's border too — crossfading as the keyboard leaves the list or comes back
/// ([`motion::FADE`]). Only a selected row has it, keyed by its key: a selection moved with the
/// keys is at its color at once, the row that takes it having had none.
pub(in crate::ui::view) fn selection_colors<E: Styled + IntoElement + 'static>(
    element: E,
    key: &str,
    focused: bool,
    border: bool,
    ui: UiColors,
) -> motion::Transition<E, f32> {
    let id = ElementId::Name(format!("plugin-row-selected-{key}").into());
    let target = if focused { 1. } else { 0. };
    element.with_transition(id, target, motion::FADE, move |element, t| {
        let element = element.bg(motion::mix(ui.list_selected_inactive, ui.list_selected, t));
        if border {
            element.border_color(motion::mix(ui.elevated_border, ui.focus_border, t))
        } else {
            element
        }
    })
}

/// [`ui::text_button`] with an icon before the label.
pub(in crate::ui::view) fn text_button_with_icon(
    id: ElementId,
    button_icon: gpui::Div,
    label: String,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(ui::ICON_BUTTON_SIZE))
        .pl(px(8.))
        .pr(px(10.))
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(move |style| motion::press(style.bg(ui.pressed)))
        .child(button_icon)
        .child(label)
}

/// A button's count (API 0.5): a small pill, as a list row's unread count — the accent on a plain
/// button (the mockup's account chips), a lighter one on the accent button.
pub(in crate::ui::view) fn count_pill(text: &str, primary: bool, ui: UiColors) -> gpui::Div {
    let (background, color) = match primary {
        true => (UiColors::tint(ui.accent_text, 0.22), ui.accent_text),
        false => (ui.accent, ui.on_accent),
    };
    div()
        .flex_none()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(4.5))
        .rounded(px(8.))
        .bg(background)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(single_line(text))
}

/// A state's dot.
pub(in crate::ui::view) fn status_dot(color: gpui::Hsla) -> gpui::Div {
    div().flex_none().size(px(7.)).rounded_full().bg(color)
}

/// The mark of a chat where the user is mentioned (API 0.5): an accent "@" in a circle `size`
/// across, as the messengers mark one.
pub(in crate::ui::view) fn mention_mark(size: f32, ui: UiColors) -> gpui::Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .bg(ui.accent)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px((size * 0.66).round()))
        .line_height(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.on_accent)
        .child("@")
}

/// The color of a tone.
/// A row's tag: a small badge in its tone (a neutral one muted, as the tree's badges).
pub(in crate::ui::view) fn tag_badge(tag: &BadgeSpec, ui: UiColors) -> gpui::Div {
    let color = match tag.tone {
        Tone::Normal | Tone::Muted => ui.text_muted,
        tone => tone_color(tone, ui),
    };
    ui::badge(single_line(&tag.text), color)
}

/// How many of a card's tags fit its line of `width` — the rest become "+N", which needs room
/// too; all of them when the width isn't known yet.
pub(in crate::ui::view) fn fitting_tags(
    tags: &[BadgeSpec],
    width: Option<f32>,
    window: &mut Window,
) -> usize {
    let Some(width) = width else {
        return tags.len();
    };
    let mut font = window.text_style().font();
    font.weight = FontWeight::MEDIUM;
    let text_system = window.text_system().clone();
    let tag_width = |text: &str| {
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text: SharedString = text.to_string().into();
        let shaped = text_system.shape_line(text, px(TAG_TEXT_SIZE), &[run], None);
        f32::from(shaped.width) + TAG_PADDING
    };
    let widths: Vec<f32> = tags
        .iter()
        .map(|tag| tag_width(&single_line(&tag.text)))
        .collect();
    fit_widths(&widths, width, |hidden| tag_width(&format!("+{hidden}")))
}
