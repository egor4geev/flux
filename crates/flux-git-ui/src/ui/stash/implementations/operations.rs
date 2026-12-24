use gpui::prelude::*;
use gpui::{Context, Window};

use crate::model::stash::{StashFiles, StashKey, diff_sides};
use crate::ui::stash::{Clear, Drop, Open, StashPanel, UnstashAsBranch, confirm_drop, unstash};
use crate::{self as git, actions::UnstashToBranch};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};
use flux_base::notifications::Notification;

impl StashPanel {
    /// ↵: the diff of a file; on a stash or a repository, opens or closes it.
    pub(in crate::ui::stash) fn open(
        &mut self,
        _: &Open,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row().cloned() else {
            return;
        };
        match &row.key {
            StashKey::File(repo, oid, path) => self.show_diff(*repo, oid, path, window, cx),
            _ if row.expandable() => self.set_expanded(&row.key, !row.expanded, cx),
            _ => {}
        }
    }

    /// The diff of a stashed file: the commit the stash was made on ↔ the stash.
    pub(in crate::ui::stash) fn show_diff(
        &mut self,
        repo: usize,
        oid: &str,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(stash) = self.find_stash(repo, oid) else {
            return;
        };
        let Some(StashFiles::Loaded(files)) = self.files.get(&(repo, oid.to_string())) else {
            return;
        };
        let Some(file) = files.iter().find(|file| file.path == path).cloned() else {
            return;
        };
        let Some(work_dir) = self
            .git
            .read(cx)
            .repos()
            .get(repo)
            .map(|entry| entry.repo.work_dir.clone())
        else {
            return;
        };
        let (left, right) = diff_sides(&stash, &file);
        let action = git::OpenCompareDiff {
            repo,
            path: work_dir.join(path),
            left,
            right,
        };
        window.dispatch_action(Box::new(action), cx);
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
