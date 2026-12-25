//! The button that tells the choice made and opens a menu of all of them.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Div, Entity, MouseButton, Stateful, Window, canvas, div, point, px};

use crate::components as ui;
use crate::context_menu::ContextMenu;
use crate::icons::{IconName, icon};
use crate::params::Param;
use crate::theme::Theme;
use crate::ui::params::implementations::field::save;
use crate::ui::params::{Choose, RowState};

/// The distance from the button to its menu.
const GAP: f32 = 4.;

/// The button without a frame, and its menu; `centered` — between the buttons of a stepper.
pub(in crate::ui::params) fn choice_button(
    param: &Rc<Param>,
    state: &Entity<RowState>,
    centered: bool,
    cx: &mut App,
) -> Stateful<Div> {
    let ui = Theme::ui(cx);
    let row = state.read(cx);
    let place = row.button.clone();
    let menu = ContextMenu::slot(
        "menu",
        row.open_menu().map(|menu| {
            let button = row.button.get();
            (menu, point(button.left(), button.bottom() + px(GAP)))
        }),
    );
    let glyph = param
        .control
        .chosen(&param.value)
        .and_then(|at| param.control.choices()[at].icon);
    let measured = canvas(move |bounds, _, _| place.set(bounds), |_, _, _, _| {})
        .absolute()
        .inset_0();
    let choose = param.clone();
    let (press, open) = (state.clone(), state.clone());
    let offered = param.clone();
    div()
        .id("choice")
        .relative()
        .flex()
        .items_center()
        .gap_1p5()
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .child(measured)
        .children(glyph.map(|name| icon(name, ui.text_muted).size(px(14.))))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(centered, |label| label.text_center())
                .child(param.value_in_words()),
        )
        .when(!centered, |button| {
            button.child(icon(IconName::ChevronDown, ui.text_muted).size(px(12.)))
        })
        .child(menu)
        .on_action(move |Choose(index): &Choose, window, cx| {
            if let Some(choice) = choose.control.choices().get(*index) {
                save(choose.as_ref().clone(), choice.value.clone(), window, cx);
            }
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            press.update(cx, |row, _| row.closing = row.menu.is_some());
        })
        .on_click(move |_, window, cx| {
            let param = offered.clone();
            open.update(cx, |row, cx| {
                row.toggle_menu(|menu| offer(menu, &param), window, cx);
            });
        })
}

/// All the choices, the one made with a check.
fn offer(menu: ContextMenu, param: &Param) -> ContextMenu {
    let chosen = param.control.chosen(&param.value);
    param
        .control
        .choices()
        .iter()
        .enumerate()
        .fold(menu, |menu, (index, choice)| {
            menu.check_entry(choice.label.clone(), chosen == Some(index), Choose(index))
        })
}

/// The button in the frame of a field.
pub(in crate::ui::params) fn select(
    param: &Rc<Param>,
    state: &Entity<RowState>,
    window: &Window,
    cx: &mut App,
) -> impl IntoElement {
    let ui = Theme::ui(cx);
    let focus = state.read(cx).focus.clone();
    let ring = crate::ui::params::implementations::keys::by_keys() && focus.is_focused(window);
    let button = choice_button(param, state, false, cx)
        .track_focus(&focus)
        .h(px(28.))
        .min_w(px(128.))
        .max_w(px(250.))
        .pl(px(10.))
        .pr(px(8.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
        .border_1();
    ui::focus_field(button, "choice-focus", ring, ui)
}
