use flux_git::MergeHow;
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Render,
    Window,
};

use crate::GitStore;
use crate::ui::branches::dialogs::{
    Confirm, Dismiss, MergeDialog, SelectNext, SelectPrevious, merge,
};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::IconName;
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::Theme;

const WAYS: [MergeHow; 3] = [MergeHow::Auto, MergeHow::AlwaysCommit, MergeHow::Squash];

fn way(how: MergeHow) -> (&'static str, Option<&'static str>) {
    match how {
        MergeHow::Auto => (
            tr("Merge"),
            Some(tr(
                "Without a commit of its own when the branch can simply move forward",
            )),
        ),
        MergeHow::AlwaysCommit => (tr("Always with a merge commit"), None),
        MergeHow::Squash => (
            tr("As one commit"),
            Some(tr("All changes of the branch become one new commit")),
        ),
    }
}

impl EventEmitter<DismissEvent> for MergeDialog {}

impl MergeDialog {
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        name: String,
        into: String,
        commits: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            git,
            repo,
            name,
            into,
            commits,
            how: MergeHow::Auto,
            focus_handle: cx.focus_handle(),
        }
    }

    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let at = WAYS.iter().position(|how| *how == self.how).unwrap_or(0);
        let next = match down {
            true => (at + 1).min(WAYS.len() - 1),
            false => at.saturating_sub(1),
        };
        self.how = WAYS[next];
        cx.notify();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        let (git, name) = (self.git.clone(), self.name.clone());
        merge(git, self.repo, name, self.how, window, cx);
    }
}

impl Focusable for MergeDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MergeDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let coming = trn(
            self.commits,
            "{n} commit joins the current branch.",
            "{n} commits join the current branch.",
        );
        let ways: Vec<_> = WAYS
            .into_iter()
            .enumerate()
            .map(|(at, how)| {
                let (label, hint) = way(how);
                sheet::option(
                    ("merge-way", at),
                    label,
                    hint.map(Into::into),
                    self.how == how,
                    ui,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.how = how;
                    cx.notify();
                }))
            })
            .collect();
        Sheet::new(IconName::Merge, trf("Merge into “{0}”", &[&self.into]))
            .keys("MergeDialog", &self.focus_handle)
            .child(sheet::pair(
                (IconName::Branch, self.name.clone()),
                (IconName::Branch, self.into.clone()),
                ui,
            ))
            .child(sheet::note(coming, &[], ui))
            .children(ways)
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(SheetButton::main(
                tr("Merge Branch"),
                cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
            ))
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, cx)))
    }
}
