//! What is done to the files selected: the diff, the file itself, a rollback, a deletion, their paths, .gitignore, a stash.

use crate::api::CommitPanelEvent;
use crate::model::commit::panel::{GroupKind, RowKey, checkable, file_name};
use crate::stash_panel::StashSelected;
use crate::ui::commit::panel::{
    AddToGitignore, CommitPanel, CopyPath, Delete, JumpToSource, Rollback, ShowDiff,
    ShowDiffWithHead, StashSelectedFiles, confirm_rollback, open_conflict,
};
use crate::{Change, GitEvent};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};
use flux_base::notification_center::NotificationGroup;
use flux_base::notifications::Notification;
use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{App, ClipboardItem, Context, Window};
use std::path::PathBuf;

impl CommitPanel {
    /// ↵ / ⌘D: the diff of the selected file (a conflicted one: the merge tool); on a node, ↵
    /// expands or collapses it.
    pub(in crate::ui::commit::panel) fn show_diff(
        &mut self,
        _: &ShowDiff,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(change) = self.selected_file().cloned() {
            if change.status == FileStatus::Conflicted {
                return open_conflict(&change, window, cx);
            }
            return self.open_diff_of(&change, cx);
        }
        if let Some(row) = self.selected_row().cloned()
            && row.expandable()
        {
            self.set_expanded(&row.key, !row.expanded, cx);
        }
    }

    /// The diff of a change: in a Claude changelist against its text before Claude, otherwise
    /// against HEAD.
    pub(in crate::ui::commit::panel) fn open_diff_of(
        &mut self,
        change: &Change,
        cx: &mut Context<Self>,
    ) {
        match self.claude_original(change, cx) {
            Some(original) => cx.emit(CommitPanelEvent::OpenClaudeDiff {
                path: change.path.clone(),
                repo: change.repo,
                original,
            }),
            None => cx.emit(CommitPanelEvent::OpenDiff(change.path.clone())),
        }
    }

    /// A file of a Claude changelist against HEAD, as the other files.
    pub(in crate::ui::commit::panel) fn show_diff_with_head(
        &mut self,
        _: &ShowDiffWithHead,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(change) = self.selected_file().cloned() {
            cx.emit(CommitPanelEvent::OpenDiff(change.path));
        }
    }

    /// F4: the selected file in its tab.
    pub(in crate::ui::commit::panel) fn jump_to_source(
        &mut self,
        _: &JumpToSource,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(change) = self.selected_file().cloned() else {
            return;
        };
        if change.status == FileStatus::Deleted {
            let message = trf("“{0}” is deleted", &[&file_name(&change.path)]);
            return self.report(GitEvent::Message(message.into()), cx);
        }
        cx.emit(CommitPanelEvent::OpenFile(change.path));
    }

    /// ⌥⌘Z: rolls back the selected changes (the checked ones, with nothing selected), after a
    /// question. Conflicted files are resolved, not rolled back.
    pub(in crate::ui::commit::panel) fn rollback(
        &mut self,
        _: &Rollback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_claude_session().is_some() {
            return self.rollback_claude(window, cx);
        }
        let changes: Vec<Change> = self
            .target_changes(cx)
            .into_iter()
            .filter(checkable)
            .collect();
        let this = cx.weak_entity();
        confirm_rollback(self.git.clone(), changes, window, cx, move |removed, cx| {
            this.update(cx, |_, cx| cx.emit(CommitPanelEvent::Removed(removed)))
                .ok();
        });
    }

    /// ⌘⌫ on unversioned files: to the Trash, after a question. Tracked files are rolled back
    /// instead (as in JetBrains IDEs, Delete doesn't touch history).
    pub(in crate::ui::commit::panel) fn delete(
        &mut self,
        _: &Delete,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths: Vec<PathBuf> = self
            .target_changes(cx)
            .into_iter()
            .filter(|change| change.status == FileStatus::Untracked)
            .map(|change| change.path)
            .collect();
        if paths.is_empty() {
            return;
        }
        let question = match paths.as_slice() {
            [path] => trf("Move “{0}” to Trash?", &[&file_name(path)]),
            _ => trf(
                "Move {0} to Trash?",
                &[&trn(paths.len(), "{n} file", "{n} files")],
            ),
        };
        let answer = Dialog::warning(question)
            .message(tr("You can restore it from the Trash."))
            .danger(tr("Move to Trash"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await != Some(0) {
                return;
            }
            let trashed = paths.clone();
            let result = cx
                .background_spawn(async move { flux_fs::trash(&trashed) })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    this.git.update(cx, |git, cx| git.refresh(cx));
                    cx.emit(CommitPanelEvent::Removed(paths));
                }
                Err(err) => {
                    let notification = Notification::error(tr("Couldn't move to Trash"))
                        .body(err.to_string())
                        .group(NotificationGroup::Files);
                    this.git.update(cx, |git, cx| git.notify(notification, cx))
                }
            })
            .ok();
        })
        .detach();
    }

    /// The selected file's (or node's) absolute path to the clipboard.
    pub(in crate::ui::commit::panel) fn copy_path(
        &mut self,
        _: &CopyPath,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row() else {
            return;
        };
        let path = match &row.key {
            RowKey::File(path) => Some(path.clone()),
            RowKey::Dir(repo, _, relative) => {
                self.repo_dir(*repo, cx).map(|dir| dir.join(relative))
            }
            RowKey::Group(repo, _) | RowKey::Repo(repo) => self.repo_dir(*repo, cx),
        };
        if let Some(path) = path {
            cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
        }
    }

    pub(in crate::ui::commit::panel) fn repo_dir(&self, repo: usize, cx: &App) -> Option<PathBuf> {
        let git = self.git.read(cx);
        git.repos()
            .get(repo)
            .map(|entry| entry.repo.work_dir.clone())
    }

    /// Adds the selected unversioned file, or directory, to `.gitignore`.
    pub(in crate::ui::commit::panel) fn add_to_gitignore(
        &mut self,
        _: &AddToGitignore,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row().cloned() else {
            return;
        };
        let path = match &row.key {
            RowKey::File(path) => path.clone(),
            RowKey::Dir(repo, GroupKind::Unversioned, relative) => {
                let Some(dir) = self.repo_dir(*repo, cx) else {
                    return;
                };
                dir.join(relative)
            }
            _ => return,
        };
        let name = file_name(&path);
        let task = self
            .git
            .update(cx, |git, cx| git.add_to_gitignore(&path, cx));
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                let notification = match result {
                    Ok(()) => Notification::success(trf("Added to .gitignore: {0}", &[&name])),
                    Err(err) => Notification::error(tr("Couldn't add to .gitignore")).body(err),
                };
                this.git.update(cx, |git, cx| {
                    git.refresh(cx);
                    git.notify(notification, cx)
                });
            })
            .ok();
        })
        .detach();
    }

    /// Stash Selected Files…: the Stash Changes dialog for the files under the selected row.
    pub(in crate::ui::commit::panel) fn stash_selected(
        &mut self,
        _: &StashSelectedFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changes: Vec<Change> = self
            .target_changes(cx)
            .into_iter()
            .filter(checkable)
            .collect();
        let Some(first) = changes.first() else {
            return;
        };
        let repo = first.repo;
        let mut paths = Vec::new();
        for change in changes.iter().filter(|change| change.repo == repo) {
            paths.push(change.relative.clone());
            // A rename takes its old path along.
            if let Some(orig) = change.orig_path.as_deref()
                && let Some(relative) = self
                    .git
                    .read(cx)
                    .repos()
                    .get(repo)
                    .and_then(|entry| entry.repo.relative(orig))
            {
                paths.push(relative);
            }
        }
        let untracked = changes
            .iter()
            .any(|change| change.repo == repo && change.status == FileStatus::Untracked);
        window.dispatch_action(
            Box::new(StashSelected {
                repo,
                paths,
                untracked,
            }),
            cx,
        );
    }
}
