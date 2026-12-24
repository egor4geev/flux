use flux_git::CommitInfo;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, Render, Window, div, px,
};

use crate::model::rebase::short;
use crate::ui::branches::dialogs::{Confirm, Dismiss, RebaseOntoDialog, rebase};
use crate::{GitStore, actions::InteractiveRebaseOnto};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::IconName;
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::{self, Theme, UiColors};

impl EventEmitter<DismissEvent> for RebaseOntoDialog {}

impl RebaseOntoDialog {
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        branch: String,
        onto: String,
        commits: Vec<CommitInfo>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            git,
            repo,
            branch,
            onto,
            commits,
            focus_handle: cx.focus_handle(),
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        rebase(self.git.clone(), self.repo, self.onto.clone(), window, cx);
    }

    /// The same commits in the interactive rebase, onto the same branch.
    fn interactive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        let action = InteractiveRebaseOnto {
            repo: self.repo,
            onto: self.onto.clone(),
        };
        window.defer(cx, move |window, cx| {
            window.dispatch_action(Box::new(action), cx)
        });
    }

    fn render_commits(&self, ui: UiColors) -> impl IntoElement + use<> {
        let rows: Vec<AnyElement> = self
            .commits
            .iter()
            .map(|commit| {
                sheet::list_row()
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::code_font())
                            .text_size(px(11.5))
                            .text_color(ui.text_muted)
                            .child(short(&commit.oid).to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(commit.summary.clone()),
                    )
                    .into_any_element()
            })
            .collect();
        sheet::list("rebase-onto-commits", rows, ui)
    }
}

impl Focusable for RebaseOntoDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for RebaseOntoDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let count = self.commits.len();
        let text = match count {
            0 => tr("The branch has no commits of its own: it simply moves forward.").to_string(),
            _ => trn(
                count,
                "{n} commit moves on top of {0}:",
                "{n} commits move on top of {0}:",
            )
            .replace("{0}", &self.onto),
        };
        let mut sheet = Sheet::new(IconName::Branch, trf("Rebase onto “{0}”", &[&self.onto]))
            .keys("RebaseOntoDialog", &self.focus_handle)
            .child(sheet::pair(
                (IconName::Branch, self.branch.clone()),
                (IconName::Branch, self.onto.clone()),
                ui,
            ))
            .child(sheet::note(text, &[&self.onto], ui));
        if count > 0 {
            sheet = sheet.child(self.render_commits(ui));
        }
        sheet = sheet.cancel(
            tr("Cancel"),
            cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
        );
        if count > 0 {
            sheet = sheet.button(SheetButton::new(
                tr("Interactive…"),
                cx.listener(|this, _: &ClickEvent, window, cx| this.interactive(window, cx)),
            ));
        }
        sheet
            .button(SheetButton::main(
                tr("Start Rebasing"),
                cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
            ))
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
    }
}
