//! Settings → Version Control: Update Project's method.

use gpui::prelude::*;
use gpui::{App, Context, Div, div, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::params::{Choice, Control, Param};
use crate::base::settings::{self, UpdatePreference};
use crate::base::theme::{self, Theme};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView, section_header};
use crate::i18n::{tr, trf};

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_version_control(cx).into_any_element());
    let icon = PageIcon::Named(IconName::Branch);
    Page::new(
        Section::VersionControl,
        Group::Coding,
        tr("Version Control"),
        icon,
        body,
    )
    .params(|_, _, cx| params(cx))
}

fn params(cx: &App) -> Vec<Param> {
    let methods = vec![
        Choice::new(UpdatePreference::Merge.key(), tr("Merge"))
            .detail(tr("Incoming commits are merged into the current branch")),
        Choice::new(UpdatePreference::Rebase.key(), tr("Rebase")).detail(tr(
            "Your local commits are replayed on top of the incoming ones",
        )),
        Choice::new(UpdatePreference::Ask.key(), tr("Ask every time"))
            .detail(tr("Update Project asks before it starts")),
    ];
    vec![Param::new(
        "git.update_method",
        tr("Update Project"),
        Control::Radio(methods),
        settings::update_method(cx).key(),
        UpdatePreference::default().key(),
        |value, _, cx| {
            if let Some(method) = value.as_str().and_then(UpdatePreference::from_key) {
                settings::set_update_method(method, cx);
            }
        },
    )]
}

impl SettingsView {
    /// Version Control: Update Project's method, as JetBrains IDEs' Settings → Git → Update.
    pub(super) fn render_version_control(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let current = settings::update_method(cx);
        let options = [
            (
                UpdatePreference::Merge,
                tr("Merge"),
                tr("Incoming commits are merged into the current branch"),
            ),
            (
                UpdatePreference::Rebase,
                tr("Rebase"),
                tr("Your local commits are replayed on top of the incoming ones"),
            ),
            (
                UpdatePreference::Ask,
                tr("Ask every time"),
                tr("Update Project asks before it starts"),
            ),
        ];
        let rows = options
            .into_iter()
            .enumerate()
            .map(|(index, (method, title, detail))| {
                let selected = current == method;
                div()
                    .id(("update-method", index))
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::set_update_method(method, cx);
                        cx.notify();
                    }))
                    .child(div().pt(px(2.)).child(ui::radio(
                        ("update-method-radio", index),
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
                tr("Version Control"),
                trf(
                    "Git: how Update Project ({0}) brings the commits of the upstream into the current branch. Local changes are stashed for the update and come back after it.",
                    &[&crate::base::keymap::shortcut("git::UpdateProject", "cmd-t")],
                ),
                ui,
            ))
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
                            .child(ui::section_label(tr("Update Project"), ui)),
                    )
                    .children(rows),
            )
    }
}
