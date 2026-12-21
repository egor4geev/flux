use super::cherry_pick_and_revert::reset_to;
use flux_git::ResetMode;
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, Window, div, px,
};

use crate::base::components as ui;
use crate::base::notifications::Notification;
use crate::base::theme::{self, Theme};
use crate::git::GitStore;
use crate::git::model::log::commit_actions::{RESET_MODES, mode_label, mode_note, short};
use crate::git::ui::log::commit_actions::{
    Confirm, Dismiss, ResetDialog, SelectNext, SelectPrevious, notify, notify_error,
};
use crate::i18n::{tr, trf};

const RESET_WIDTH: f32 = 480.;

impl EventEmitter<DismissEvent> for ResetDialog {}

impl Focusable for ResetDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ResetDialog {
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        oid: String,
        branch: String,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            git,
            repo,
            oid,
            branch,
            mode: ResetMode::Mixed,
            focus_handle: cx.focus_handle(),
        }
    }

    fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        let at = RESET_MODES
            .iter()
            .position(|m| *m == self.mode)
            .unwrap_or(1) as isize;
        let at = (at + step).rem_euclid(RESET_MODES.len() as isize) as usize;
        self.mode = RESET_MODES[at];
        cx.notify();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (repo, oid, mode, branch) =
            (self.repo, self.oid.clone(), self.mode, self.branch.clone());
        let git = self.git.clone();
        cx.emit(DismissEvent);
        let task = git.update(cx, |git, cx| reset_to(git, repo, oid.clone(), mode, cx));
        window
            .spawn(cx, async move |cx| {
                let result = task.await;
                cx.update(|_, cx| match result {
                    Ok(()) => {
                        let title = trf("Reset '{0}' to {1}", &[&branch, &short(&oid)]);
                        notify(&git, repo, Notification::success(title), cx)
                    }
                    Err(error) => notify_error(&git, repo, tr("Reset failed"), &error, cx),
                })
                .ok();
            })
            .detach();
    }
}

impl Render for ResetDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        if !self.focus_handle.contains_focused(window, cx) {
            window.focus(&self.focus_handle);
        }
        let options = RESET_MODES.iter().enumerate().map(|(at, mode)| {
            let mode = *mode;
            let selected = self.mode == mode;
            div()
                .id(("reset-mode", at))
                .flex()
                .gap_2()
                .p_2()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.mode = mode;
                    cx.notify();
                    if event.click_count() == 2 {
                        this.confirm(window, cx);
                    }
                }))
                .child(
                    div()
                        .pt(px(2.))
                        .child(ui::radio(("reset-radio", at), selected, ui)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .font_weight(FontWeight::MEDIUM)
                                .child(mode_label(mode))
                                .when(mode == ResetMode::Hard, |label| {
                                    label.child(
                                        crate::base::icons::icon(
                                            crate::base::icons::IconName::Warning,
                                            ui.warning,
                                        )
                                        .size(px(13.)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(if mode == ResetMode::Hard {
                                    ui.warning
                                } else {
                                    ui.dim
                                })
                                .child(mode_note(mode)),
                        ),
                )
        });
        ui::popover(ui)
            .key_context("ResetDialog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(-1, cx)))
            .w(px(RESET_WIDTH))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(theme::TEXT_LG))
                            .child(tr("Git Reset")),
                    )
                    .child(div().text_color(ui.text_muted).child(trf(
                        "Reset '{0}' to {1}",
                        &[&self.branch, &short(&self.oid)],
                    ))),
            )
            .child(div().flex().flex_col().children(options))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::text_button("reset-cancel", tr("Cancel"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        ui::primary_button("reset-confirm", tr("Reset"), true, ui)
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}
