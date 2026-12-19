use flux_git::UpdateMethod;
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight,
    Render, WeakEntity, Window, div, px,
};

use crate::base::components::{self as ui, CheckState};
use crate::base::icons::{IconName, icon};
use crate::base::settings::{self, UpdatePreference};
use crate::base::theme::{self, Theme};
use crate::git::ui::sync::{
    Confirm, Dismiss, SelectNext, SelectPrevious, UpdateDialog, run_update,
};
use crate::i18n::tr;
use crate::workspace::Workspace;

/// The Update Project question and the Pull dialog.
const UPDATE_WIDTH: f32 = 520.;

impl EventEmitter<DismissEvent> for UpdateDialog {}

impl UpdateDialog {
    pub(in crate::git::ui::sync) fn new(
        workspace: WeakEntity<Workspace>,
        repos: Vec<usize>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            workspace,
            repos,
            rebase: false,
            remember: false,
            focus_handle: cx.focus_handle(),
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let method = if self.rebase {
            UpdateMethod::Rebase
        } else {
            UpdateMethod::Merge
        };
        if self.remember {
            let preference = match method {
                UpdateMethod::Merge => UpdatePreference::Merge,
                UpdateMethod::Rebase => UpdatePreference::Rebase,
            };
            settings::set_update_method(preference, cx);
        }
        cx.emit(DismissEvent);
        let repos = std::mem::take(&mut self.repos);
        self.workspace
            .update(cx, |workspace, cx| {
                run_update(workspace, repos, method, window, cx)
            })
            .ok();
    }

    fn option(
        &self,
        id: &'static str,
        rebase: bool,
        title: &'static str,
        detail: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let selected = self.rebase == rebase;
        div()
            .id(id)
            .flex()
            .gap_2p5()
            .px_2()
            .py_1p5()
            .rounded(px(ui::RADIUS_MD))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.rebase = rebase;
                cx.notify();
            }))
            .child(
                div()
                    .pt(px(2.))
                    .child(ui::radio((id, 0usize), selected, ui)),
            )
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
    }
}

impl Focusable for UpdateDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for UpdateDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let keys = ui::shortcut_in(&Confirm, &self.focus_handle, window, cx);
        ui::popover(ui)
            .key_context("UpdateDialog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.rebase = true;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.rebase = false;
                cx.notify();
            }))
            .w(px(UPDATE_WIDTH))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon(IconName::Update, ui.text_muted).size(px(15.)))
                    .child(tr("Update Project")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .px_2()
                            .pb_1()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(tr("How should the incoming commits join your branch?")),
                    )
                    .child(self.option(
                        "update-merge",
                        false,
                        tr("Merge incoming changes into the current branch"),
                        tr("A merge commit joins them, unless your branch can simply move forward"),
                        cx,
                    ))
                    .child(self.option(
                        "update-rebase",
                        true,
                        tr("Rebase the current branch on top of incoming changes"),
                        tr("Your local commits are replayed on top: the history stays a line"),
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("update-remember")
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .hover(move |style| style.text_color(ui.foreground))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.remember = !this.remember;
                                cx.notify();
                            }))
                            .child(ui::checkbox(
                                "update-remember-check",
                                CheckState::from_bool(self.remember),
                                ui,
                            ))
                            .child(tr("Don't show again")),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::text_button("update-cancel", tr("Cancel"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        ui::primary_button("update-ok", tr("Update"), true, ui)
                            .tooltip(ui::tooltip(tr("Update"), keys))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.confirm(window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(tr(
                        "You can change this later in Settings → Version Control",
                    )),
            )
    }
}
