//! The controls whose value is chosen, not typed.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Div, Entity, KeyDownEvent, Stateful, Window, div, px};

use crate::components as ui;
use crate::i18n::tr;
use crate::icons::{IconName, icon};
use crate::params::Param;
use crate::theme::{self, Theme, UiColors};
use crate::ui::params::implementations::choice_menu::choice_button;
use crate::ui::params::implementations::field::save;
use crate::ui::params::implementations::keys::by_keys;
use crate::ui::params::implementations::param_row::{PADDING, hint};
use crate::ui::params::{Corners, RowState};

/// How strong the backdrop of a row under the mouse is: a whole row is much to light up.
pub(in crate::ui::params) const ROW_HOVER: f32 = 0.025;

/// How much what can't be changed is dimmed, as an unavailable button is.
pub(in crate::ui::params) const UNAVAILABLE: f32 = 0.45;

/// The labels of segments wider than this take a line of their own.
const SIDE_WIDTH: f32 = 330.;

/// In a window narrower than this even the segments that fit beside a name may need two lines.
const TIGHT: f32 = 600.;

/// The width of a letter and of what is around a label, about.
const LETTER: f32 = 7.2;

const SEGMENT_PADDING: f32 = 10.;

/// Whether the segments fit beside the name; by their letters: they are laid out later.
pub(in crate::ui::params) fn fits_beside(param: &Param) -> bool {
    let width: f32 = param
        .control
        .choices()
        .iter()
        .map(|choice| {
            let icon = if choice.icon.is_some() { 20. } else { 0. };
            choice.label.chars().count() as f32 * LETTER + 2. * SEGMENT_PADDING + icon
        })
        .sum();
    width <= SIDE_WIDTH
}

/// The other value of a switch.
pub(in crate::ui::params) fn flip(param: &Param, window: &mut Window, cx: &mut App) {
    save(param.clone(), (param.value != true).into(), window, cx);
}

/// ← and → (a stepper, segments) or ↑ and ↓ (a list of radio buttons) choose the next one.
fn choose_by_keys(
    param: &Rc<Param>,
    less: &'static str,
    more: &'static str,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    let param = param.clone();
    move |event, window, cx| {
        let key = event.keystroke.key.as_str();
        if event.keystroke.modifiers.modified() || (key != less && key != more) {
            return;
        }
        if let Some(choice) = param.control.next_choice(&param.value, key == more) {
            save(param.as_ref().clone(), choice.value.clone(), window, cx);
        }
        cx.stop_propagation();
    }
}

/// A few short choices side by side.
pub(in crate::ui::params) fn segments(
    param: &Rc<Param>,
    state: &Entity<RowState>,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let ui = Theme::ui(cx);
    let row = state.read(cx);
    let places = row.segments.clone();
    let chosen = param.control.chosen(&param.value);
    let pill = places.raised_pill(chosen, "pill", ui);
    let ring = by_keys() && row.focus.is_focused(window);
    let tight = window.viewport_size().width < px(TIGHT);
    let parts = param
        .control
        .choices()
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let on = chosen == Some(index);
            let color = if on { ui.foreground } else { ui.text_muted };
            let (param, value) = (param.clone(), choice.value.clone());
            div()
                .id(("segment", index))
                .relative()
                .flex_none()
                .h(px(24.))
                .px(px(SEGMENT_PADDING))
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(ui::RADIUS_SM))
                .whitespace_nowrap()
                .text_size(px(12.5))
                .text_color(color)
                .cursor_pointer()
                .when(!on, |part| {
                    part.hover(move |style| style.text_color(ui.foreground))
                })
                .child(places.measure(index))
                .children(choice.icon.map(|name| icon(name, color).size(px(14.))))
                .child(choice.label.clone())
                .when(!choice.detail.is_empty(), |part| {
                    part.tooltip(ui::tooltip(choice.detail.clone(), None))
                })
                .on_click(move |_, window, cx| {
                    save(param.as_ref().clone(), value.clone(), window, cx);
                })
        });
    let frame = div()
        .id("segments")
        .track_focus(&row.focus)
        .on_key_down(choose_by_keys(param, "left", "right"))
        .relative()
        .max_w_full()
        .flex()
        // Beside the name they fit as they are: a fraction of a pixel at another scale of the
        // interface must not send the last one to a line of its own.
        .when(!fits_beside(param) || tight, |frame| frame.flex_wrap())
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(ui::RADIUS_SM + 2.))
        .bg(ui.pressed)
        .child(places.measure_origin())
        .children(pill)
        .children(parts);
    ui::focus_halo(frame, "segments-focus", ring, ui)
}

/// Less, the value with a menu of all of them, more.
pub(in crate::ui::params) fn stepper(
    param: &Rc<Param>,
    state: &Entity<RowState>,
    window: &Window,
    cx: &mut App,
) -> impl IntoElement {
    let ui = Theme::ui(cx);
    let focus = state.read(cx).focus.clone();
    let ring = by_keys() && focus.is_focused(window);
    let step = |id: &'static str, name: IconName, tip: &'static str, more: bool| {
        let next = param
            .control
            .next_choice(&param.value, more)
            .map(|choice| choice.value.clone());
        let param = param.clone();
        let radius = px(ui::RADIUS_SM - 1.);
        let button = div()
            .id(id)
            .flex_none()
            .w(px(28.))
            .h(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .map(|button| {
                if more {
                    button.rounded_r(radius)
                } else {
                    button.rounded_l(radius)
                }
            })
            .child(icon(name, ui.text_soft).size(px(13.)));
        match next {
            Some(value) => button
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .active(move |style| style.bg(ui.pressed))
                .tooltip(ui::tooltip(tip, None))
                .on_click(move |_, window, cx| {
                    save(param.as_ref().clone(), value.clone(), window, cx);
                }),
            None => button.opacity(UNAVAILABLE),
        }
    };
    let (less, more) = (
        step("less", IconName::Minus, tr("Decrease"), false),
        step("more", IconName::Plus, tr("Increase"), true),
    );
    let frame = div()
        .id("stepper")
        .on_key_down(choose_by_keys(param, "left", "right"))
        .flex_none()
        .flex()
        .items_center()
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .child(less)
        .child(
            choice_button(param, state, true, cx)
                .track_focus(&focus)
                .h(px(26.))
                .min_w(px(66.))
                .px(px(6.)),
        )
        .child(more);
    ui::focus_field(frame, "stepper-focus", ring, ui)
}

/// A line per choice, under the row with the name.
pub(in crate::ui::params) fn radio(
    param: &Rc<Param>,
    state: &Entity<RowState>,
    corners: Corners,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let ui = Theme::ui(cx);
    let focus = state.read(cx).focus.clone();
    let ring = by_keys() && focus.is_focused(window);
    let chosen = param.control.chosen(&param.value);
    let last = param.control.choices().len().saturating_sub(1);
    let options = param
        .control
        .choices()
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let on = chosen == Some(index);
            let corners = Corners {
                top: false,
                bottom: corners.bottom && index == last,
            };
            let (param, value) = (param.clone(), choice.value.clone());
            let line = corners
                .round(div().id(("option", index)))
                .w_full()
                .min_h(px(40.))
                .px(px(PADDING))
                .py(px(8.))
                .flex()
                .items_center()
                .gap(px(11.))
                .border_t_1()
                .border_color(ui.divider)
                .when(on && ring, |line| line.bg(ui.accent_soft))
                .child(ui::radio("mark", on, ui))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(choice.label.clone())
                        .when(!choice.detail.is_empty(), |text| {
                            text.child(hint(ui).child(choice.detail.clone()))
                        }),
                );
            if !param.enabled {
                return line.opacity(UNAVAILABLE);
            }
            line.cursor_pointer()
                .hover(move |style| style.bg(row_hover(ui)))
                .on_click(move |_, window, cx| {
                    save(param.as_ref().clone(), value.clone(), window, cx);
                })
        });
    div()
        .id("options")
        .w_full()
        .flex()
        .flex_col()
        .when(param.enabled, |list| {
            list.track_focus(&focus)
                .on_key_down(choose_by_keys(param, "up", "down"))
        })
        .children(options)
}

/// What a whole row under the mouse is lit up with.
pub(in crate::ui::params) fn row_hover(ui: UiColors) -> gpui::Hsla {
    UiColors::tint(ui.foreground, ROW_HOVER)
}

/// A way to the page of what can't be changed here.
pub(in crate::ui::params) fn way(ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(tr("Open"))
        .child(icon(IconName::ChevronRight, ui.text_muted).size(px(13.)))
}
