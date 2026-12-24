//! Settings → Notifications: Do Not Disturb and every group's display.

use gpui::prelude::*;
use gpui::{Context, Div, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::notification_center::{self, Display};
use crate::base::settings;
use crate::base::theme::{self, Theme};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView, section_header};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_notifications(cx).into_any_element());
    let icon = PageIcon::Named(IconName::Bell);
    Page::new(
        Section::Notifications,
        Group::Basics,
        tr("Notifications"),
        icon,
        body,
    )
}

impl SettingsView {
    /// Notifications: Do Not Disturb, then a row per group with its display.
    pub(super) fn render_notifications(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let quiet = settings::do_not_disturb(cx);
        let rows: Vec<_> = notification_center::groups(cx)
            .into_iter()
            .enumerate()
            .map(|(index, info)| {
                let key = info.group.key();
                let current = notification_center::display_of(&info.group, cx);
                let segments = self
                    .display_choices
                    .borrow_mut()
                    .entry(key.to_string())
                    .or_default()
                    .clone();
                let pill = segments.pill(
                    Display::ALL.iter().position(|display| *display == current),
                    "display-pill",
                    ui,
                );
                let own_backdrop = pill.is_none();
                let choices = Display::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(place, display)| {
                        let key = key.clone();
                        let selected = display == current;
                        div()
                            .id(SharedString::from(format!(
                                "display-{index}-{}",
                                display.key()
                            )))
                            .px_2()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .rounded(px(ui::RADIUS_SM))
                            .text_size(px(theme::TEXT_SM))
                            .cursor_pointer()
                            .when(selected, |choice| choice.text_color(ui.foreground))
                            .when(selected && own_backdrop, |choice| {
                                choice.bg(ui.list_selected)
                            })
                            .when(!selected, |choice| {
                                choice.text_color(ui.text_muted).hover(move |style| {
                                    style.bg(ui.hover).text_color(ui.foreground)
                                })
                            })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                settings::set_notification_display(&key, display, cx);
                                cx.notify();
                            }))
                            .child(segments.measure(place))
                            .child(display.label())
                    });
                div()
                    // The id lets the hover fade.
                    .id(("notification-group", index))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_1p5()
                    .rounded(px(ui::RADIUS_MD))
                    .hover(move |style| style.bg(ui.hover))
                    .child(div().flex_1().min_w_0().truncate().child(info.title))
                    // A segmented choice: one of four, the chosen one highlighted.
                    .child(
                        div()
                            .flex_none()
                            .relative()
                            .flex()
                            .gap_0p5()
                            .p_0p5()
                            .rounded(px(ui::RADIUS_MD))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.input_border)
                            .child(segments.measure_origin())
                            .children(pill)
                            .children(choices),
                    )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("Notifications"),
                tr(
                    "Results of operations, errors and background tasks go to the Notifications window; a card in the corner shows them as they happen. Choose how each group shows.",
                ),
                ui,
            ))
            .child(
                div()
                    .id("do-not-disturb")
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::set_do_not_disturb(!quiet, cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Do not disturb"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "No cards in the corner; notifications still go to the Notifications window.",
                                    )),
                            ),
                    )
                    .child(ui::switch("do-not-disturb-switch", quiet, ui)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .p_1()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .when(quiet, |groups| groups.opacity(0.6))
                    .child(
                        div()
                            .px_3()
                            .pt_2()
                            .pb_1()
                            .child(ui::section_label(tr("Groups"), ui)),
                    )
                    .children(rows),
            )
    }
}
