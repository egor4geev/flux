use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::appearance_settings::AppearancePage;

impl AppearancePage {
    /// Choices in a row, one of them in use: its pill glides to the one chosen next. As wide as they
    /// are; they wrap where the page is narrow. None is marked while `current` isn't among them.
    pub(in crate::frame::ui::appearance_settings) fn segmented<T: PartialEq + Copy + 'static>(
        &self,
        id: &'static str,
        choices: Vec<(T, SharedString)>,
        current: T,
        choose: impl Fn(T, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let places = self.segments.borrow_mut().entry(id).or_default().clone();
        let selected = choices.iter().position(|(value, _)| *value == current);
        // Until the places are known (the first frame), the chosen one has a backdrop of its own.
        let pill = places.pill(selected, "pill", ui);
        let own_backdrop = pill.is_none();
        let choose = Rc::new(choose);
        let measured = places.clone();
        let segments = choices
            .into_iter()
            .enumerate()
            .map(move |(index, (value, label))| {
                let choose = choose.clone();
                let selected = selected == Some(index);
                div()
                    .id((id, index))
                    .flex_none()
                    .min_w(px(36.))
                    .h(px(26.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_SM))
                    .cursor_pointer()
                    .text_color(if selected {
                        ui.accent_text
                    } else {
                        ui.text_muted
                    })
                    .when(selected, |segment| {
                        segment.font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(selected && own_backdrop, |segment| {
                        segment.bg(ui.list_selected)
                    })
                    .when(!selected, |segment| {
                        segment
                            .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                            .active(move |style| style.bg(ui.pressed))
                    })
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        choose(value, cx);
                        cx.notify();
                    }))
                    .child(measured.measure(index))
                    .child(label)
            });
        div().flex().max_w_full().child(
            div()
                .id(id)
                .relative()
                .flex()
                .flex_wrap()
                .gap_1()
                .p_1()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .child(places.measure_origin())
                .children(pill)
                .children(segments),
        )
    }
}

/// The settings of one group: rows in a frame.
pub(in crate::frame::ui::appearance_settings) fn card(rows: Vec<Div>, ui: UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.island_border)
        .children(rows.into_iter().enumerate().map(|(index, row)| {
            row.when(index > 0, |row| row.border_t_1().border_color(ui.divider))
        }))
}

/// A setting of a [`card`]: what it is on the left, its control on the right — or under, where the
/// page is narrow.
pub(in crate::frame::ui::appearance_settings) fn setting_row(
    title: &'static str,
    detail: &'static str,
    control: impl IntoElement,
    ui: UiColors,
) -> Div {
    div()
        .p_3()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_2()
        .child(
            div()
                .flex_1()
                .min_w(px(190.))
                .flex()
                .flex_col()
                .gap_0p5()
                .child(title)
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(detail),
                ),
        )
        .child(control)
}

/// A [`setting_row`] with a switch: a click anywhere in the row turns it, as in the other rows with
/// switches of Settings.
pub(in crate::frame::ui::appearance_settings) fn switch_setting(
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    on: bool,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: UiColors,
) -> Div {
    div().child(
        setting_row(title, detail, ui::switch("switch", on, ui), ui)
            .id(id)
            .cursor_pointer()
            .on_click(toggle),
    )
}
