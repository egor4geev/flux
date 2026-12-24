//! Settings → System Settings: how projects open.

use gpui::prelude::*;
use gpui::{Context, Div, div, px};

use crate::base::components as ui;
use crate::base::settings::{self, OpenProjectIn};
use crate::base::theme::{self, Theme};
use crate::frame::ui::settings_view::{SettingsView, section_header};
use crate::i18n::tr;

impl SettingsView {
    /// System Settings: reopening the projects on startup, and where another project opens.
    pub(super) fn render_system(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let projects = settings::projects(cx);
        let reopen = projects.reopen;
        let options = [
            (
                OpenProjectIn::NewWindow,
                tr("New window"),
                tr("The project gets a window of its own; the open one stays as it is"),
            ),
            (
                OpenProjectIn::ThisWindow,
                tr("This window"),
                tr(
                    "The open project closes, keeping its tabs for next time, and the new one takes its place",
                ),
            ),
            (
                OpenProjectIn::Ask,
                tr("Ask"),
                tr("Flux asks every time; “Don’t ask again” remembers the answer here"),
            ),
        ];
        let rows = options
            .into_iter()
            .enumerate()
            .map(|(index, (choice, title, detail))| {
                let selected = projects.open_in == choice;
                div()
                    .id(("open-project-in", index))
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::update_projects(cx, |projects| projects.open_in = choice);
                        cx.notify();
                    }))
                    .child(div().pt(px(2.)).child(ui::radio(
                        ("open-project-in-radio", index),
                        selected,
                        ui,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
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
            });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("System Settings"),
                tr("How Flux opens projects: when it starts, and when the window already has one."),
                ui,
            ))
            .child(
                div()
                    .id("reopen-projects")
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::update_projects(cx, |projects| projects.reopen = !reopen);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Reopen projects on startup"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "Flux started from the Dock or the Finder opens the projects that were open when it quit.",
                                    )),
                            ),
                    )
                    .child(ui::switch("reopen-projects-switch", reopen, ui)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .child(
                        div()
                            .px_3()
                            .pt_2()
                            .pb_1()
                            .child(ui::section_label(tr("Open project in"), ui)),
                    )
                    .children(rows),
            )
    }
}
