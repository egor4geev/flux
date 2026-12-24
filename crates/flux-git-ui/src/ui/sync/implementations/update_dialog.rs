use flux_git::UpdateMethod;
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Render,
    Window,
};

use crate::GitStore;
use crate::ui::sync::{Confirm, Dismiss, SelectNext, SelectPrevious, UpdateDialog, run_update};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::settings::{self, UpdatePreference};
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::Theme;

impl EventEmitter<DismissEvent> for UpdateDialog {}

impl UpdateDialog {
    pub fn new(git: Entity<GitStore>, repos: Vec<usize>, cx: &mut Context<Self>) -> Self {
        Self {
            git,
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
        run_update(self.git.clone(), repos, method, window, cx);
    }

    /// The branch the commits join, when there is one repository to update.
    fn question(&self, cx: &App) -> String {
        let branch = match self.repos.as_slice() {
            &[repo] => self.git.read(cx).current_branch(repo),
            _ => None,
        };
        match branch {
            Some(branch) => trf("How should the incoming commits join “{0}”?", &[&branch]),
            None => tr("How should the incoming commits join your branches?").to_string(),
        }
    }

    fn choose(&mut self, rebase: bool, cx: &mut Context<Self>) {
        self.rebase = rebase;
        cx.notify();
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
        let merge = sheet::option(
            "update-merge",
            tr("Merge incoming changes into the current branch"),
            Some(
                tr("A merge commit joins them, unless your branch can simply move forward").into(),
            ),
            !self.rebase,
            ui,
        );
        let rebase = sheet::option(
            "update-rebase",
            tr("Rebase the current branch on top of incoming changes"),
            Some(tr("Your local commits are replayed on top: the history stays a line").into()),
            self.rebase,
            ui,
        );
        let remember = sheet::check(
            "update-remember",
            tr("Don't show again"),
            Some(tr("You can change this later in Settings → Version Control").into()),
            self.remember,
            ui,
        );
        Sheet::new(IconName::Update, tr("Update Project"))
            .keys("UpdateDialog", &self.focus_handle)
            .child(sheet::text(self.question(cx), ui))
            .child(
                merge.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose(false, cx))),
            )
            .child(
                rebase.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose(true, cx))),
            )
            .child(ui::divider(ui))
            .child(
                remember.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.remember = !this.remember;
                    cx.notify();
                })),
            )
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(SheetButton::main(
                tr("Update"),
                cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
            ))
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.choose(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.choose(false, cx)))
    }
}
