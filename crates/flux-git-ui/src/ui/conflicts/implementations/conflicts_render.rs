use flux_git::{ConflictSide, RepoState};
use gpui::prelude::*;
use gpui::{ClickEvent, Context, DismissEvent, Render, Window, div, px};

use crate::model::conflicts::describe;
use crate::ui::conflicts::{
    AcceptLeftColumn, AcceptRightColumn, ConflictsDialog, Dismiss, ExtendNext, ExtendPrevious,
    MergeSelected, SelectNext, SelectPrevious,
};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::sheet::{self, Sheet, SheetButton, SheetTone};
use flux_base::theme::Theme;

const WIDTH: f32 = 740.;

impl Render for ConflictsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let (repo, state) = self.at_work(cx);
        let git = self.git.read(cx);
        let what = format!("{}.", describe(git, repo));
        let what = match git.repos_in_progress().len() > 1 {
            true => format!("{}: {what}", git.repo_name(repo)),
            false => what,
        };
        let done = self.rows.is_empty();
        let resolved = self.resolved.clone().map(|note| {
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(12.5))
                .text_color(ui.text_muted)
                .child(icon(IconName::CheckCircle, ui.success).size(px(13.)))
                .child(div().min_w_0().truncate().child(note))
        });
        let stopped = !matches!(state, RepoState::Normal | RepoState::Bisecting);
        let mut dialog = Sheet::new(IconName::Warning, tr("Conflicts"))
            .tone(SheetTone::Question)
            .width(WIDTH)
            .keys("ConflictsDialog", &self.focus_handle)
            .child(sheet::text(what, ui))
            .child(self.render_box(window, cx))
            .children(resolved);
        if stopped {
            let abort = cx.listener(|this, _: &ClickEvent, window, cx| this.abort(window, cx));
            dialog = dialog.button(SheetButton::new(tr("Abort…"), abort).danger().left());
        }
        dialog = dialog.cancel(
            tr("Close"),
            cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
        );
        if done {
            let label = match state {
                RepoState::Merging => tr("Go to Commit"),
                RepoState::Normal | RepoState::Bisecting => tr("Show Stashes"),
                _ => tr("Continue"),
            };
            let next = cx.listener(|this, _: &ClickEvent, window, cx| this.go_on(window, cx));
            dialog = dialog.button(SheetButton::main(label, next));
        }
        dialog
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_cursor(1, false, cx)))
            .on_action(
                cx.listener(|this, _: &SelectPrevious, _, cx| this.move_cursor(-1, false, cx)),
            )
            .on_action(cx.listener(|this, _: &ExtendNext, _, cx| this.move_cursor(1, true, cx)))
            .on_action(
                cx.listener(|this, _: &ExtendPrevious, _, cx| this.move_cursor(-1, true, cx)),
            )
            .on_action(cx.listener(|this, _: &MergeSelected, window, cx| this.confirm(window, cx)))
            .on_action(
                cx.listener(|this, _: &AcceptLeftColumn, _, cx| {
                    this.accept(ConflictSide::Ours, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &AcceptRightColumn, _, cx| {
                this.accept(ConflictSide::Theirs, cx)
            }))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
    }
}
