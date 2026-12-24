use gpui::{Context, Window};

use crate::actions::UnstashToBranch;
use crate::model::stash::StashKey;
use crate::ui::stash::{Clear, Drop, Open, StashPanel, UnstashAsBranch, confirm_drop, unstash};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};
use flux_base::notifications::Notification;

impl StashPanel {
    /// ↵: from a stash to its files; opens or closes a repository.
    pub(in crate::ui::stash) fn open(
        &mut self,
        _: &Open,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.selected.clone() {
            Some(StashKey::Repo(repo)) => {
                let open = self.collapsed.contains(&repo);
                self.set_expanded(repo, open, cx)
            }
            Some(StashKey::Stash(..)) => self.focus_files(window, cx),
            None => {}
        }
    }

    pub(in crate::ui::stash) fn apply(
        &mut self,
        pop: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((repo, stash)) = self.selected_stash() else {
            return;
        };
        unstash(self.git.clone(), repo, stash, pop, window, cx);
    }

    pub(in crate::ui::stash) fn unstash_as_branch(
        &mut self,
        _: &UnstashAsBranch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((repo, stash)) = self.selected_stash() else {
            return;
        };
        let action = UnstashToBranch {
            repo,
            oid: stash.oid,
        };
        window.dispatch_action(Box::new(action), cx);
    }

    pub(in crate::ui::stash) fn drop_stash(
        &mut self,
        _: &Drop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((repo, stash)) = self.selected_stash() else {
            return;
        };
        confirm_drop(self.git.clone(), repo, stash, window, cx);
    }

    pub(in crate::ui::stash) fn clear(
        &mut self,
        _: &Clear,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.selected_repo() else {
            return;
        };
        let count = self
            .lists
            .iter()
            .find(|(index, _, _)| *index == repo)
            .map_or(0, |(_, _, stashes)| stashes.len());
        if count == 0 {
            return;
        }
        let several = self.lists.len() > 1;
        let name = self.git.read(cx).repo_name(repo);
        let question = if several {
            trf("Clear all stashes of {0}?", &[&name])
        } else {
            tr("Clear all stashes?").to_string()
        };
        let detail = trn(
            count,
            "{n} stash will be deleted. This can't be undone.",
            "{n} stashes will be deleted. This can't be undone.",
        );
        let answer = Dialog::warning(question)
            .message(detail)
            .danger(tr("Clear"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        let git = self.git.clone();
        cx.spawn(async move |_, cx| {
            if answer.await != Some(0) {
                return;
            }
            let Ok(task) = git.update(cx, |git, cx| git.clear_stashes(repo, cx)) else {
                return;
            };
            let result = task.await;
            git.update(cx, |git, cx| match result {
                Ok(()) => git.notify(
                    Notification::success(trn(count, "Cleared {n} stash", "Cleared {n} stashes")),
                    cx,
                ),
                Err(err) => git.notify_error(tr("Couldn't clear the stashes"), &err, cx),
            })
            .ok();
        })
        .detach();
    }
}
