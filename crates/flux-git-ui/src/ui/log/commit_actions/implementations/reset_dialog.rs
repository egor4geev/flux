use super::cherry_pick_and_revert::reset_to;
use flux_git::ResetMode;
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Render,
    Window,
};

use crate::GitStore;
use crate::model::log::commit_actions::{RESET_MODES, mode_label, mode_note, short};
use crate::ui::log::commit_actions::{
    Confirm, Dismiss, ResetDialog, SelectNext, SelectPrevious, notify, notify_error,
};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::IconName;
use flux_base::notifications::Notification;
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::Theme;

/// The commits that leave are counted up to here.
const COUNTED: usize = 999;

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
        let read = git.update(cx, |git, cx| {
            let oid = oid.clone();
            git.read(repo, cx, move |repo| {
                let subject = flux_git::log::commit_details(repo, &oid)?.commit.summary;
                let (leaving, _) = flux_git::compare_commits(repo, "HEAD", &oid, COUNTED)?;
                Ok((subject, leaving.len()))
            })
        });
        cx.spawn(async move |this, cx| {
            if let Ok(leaving) = read.await {
                this.update(cx, |this, cx| {
                    this.leaving = Some(leaving);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            git,
            repo,
            oid,
            branch,
            mode: ResetMode::Mixed,
            leaving: None,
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
        let title = trf("Reset “{0}” to {1}", &[&self.branch, &short(&self.oid)]);
        let note = match &self.leaving {
            None => " ".to_string(),
            Some((subject, 0)) => subject.clone(),
            Some((subject, count)) => {
                let leaving = trn(
                    *count,
                    "{n} commit leaves the branch.",
                    "{n} commits leave the branch.",
                );
                format!("{}. {leaving}", subject.trim_end_matches('.'))
            }
        };
        let modes: Vec<_> = RESET_MODES
            .iter()
            .enumerate()
            .map(|(at, &mode)| {
                sheet::option(
                    ("reset-mode", at),
                    mode_label(mode),
                    Some(mode_note(mode).into()),
                    self.mode == mode,
                    ui,
                )
                .on_click(cx.listener(
                    move |this, event: &ClickEvent, window, cx| {
                        this.mode = mode;
                        cx.notify();
                        if event.click_count() == 2 {
                            this.confirm(window, cx);
                        }
                    },
                ))
            })
            .collect();
        Sheet::new(IconName::Rollback, title)
            .keys("ResetDialog", &self.focus_handle)
            .child(sheet::note(note, &[], ui))
            .children(modes)
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(
                SheetButton::main(
                    tr("Reset"),
                    cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
                )
                .danger(),
            )
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(-1, cx)))
    }
}
