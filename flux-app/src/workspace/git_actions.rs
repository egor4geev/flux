//! Window-level Git actions and dialog openers for the store, VCS menu, compare, push, stash, and
//! conflicts dialogs.

use std::path::PathBuf;

use flux_git_store::actions::{
    Commit, Push, Refresh, ShowDiff, ShowGitOutput, ToggleCommitWindow, VcsOperations,
};
use gpui::prelude::*;
use gpui::{Context, Div, SharedString, Window};

use super::Workspace;
use super::git_dialogs::after_this_action;
use crate::base::context_menu;
use crate::base::dialog::Dialog;
use crate::git;
use crate::git::actions::{OpenCompareDiff, StashSelected, UnstashToBranch};
use crate::git::api::CompareEvent;
use crate::git::compare_dialog::CompareDialog;
use crate::git::conflicts_dialog::{
    ConflictsDialog, abort_operation, continue_operation, drop_emptied, repo_in_progress,
    skip_commit,
};
use crate::git::push_dialog::PushDialog;
use crate::git::stash_panel::{StashDialog, drop_by_oid, stash_by_oid, unstash_to_branch_dialog};
use crate::git::vcs_menu::{RollbackFile, build_menu, rollback_file};
use crate::i18n::tr;

impl Workspace {
    /// Opens the push dialog for all repositories in the window (or closes it when open).
    pub(crate) fn open_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let git = self.git().clone();
        if git.read(cx).repos().is_empty() {
            let message = tr("No Git repository");
            return git.update(cx, |git, cx| {
                git.report(git::GitEvent::Message(message.into()), cx)
            });
        }
        self.toggle_dialog(window, cx, move |window, cx| {
            PushDialog::new(git, None, window, cx)
        });
    }

    /// Opens the push dialog targeting one chosen local branch of `repo`.
    pub(crate) fn open_push_for_branch(
        &mut self,
        repo: usize,
        branch: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        if git.read(cx).repos().get(repo).is_none() {
            return;
        }
        self.toggle_dialog(window, cx, move |window, cx| {
            PushDialog::new(git, Some((repo, branch)), window, cx)
        });
    }

    /// Opens the Conflicts dialog when an operation stops on conflicts (no-op if already open).
    /// `resolved` — a file of a repository the merge tool has just resolved, and the line about it.
    pub(crate) fn show_conflicts_dialog(
        &mut self,
        resolved: Option<(usize, SharedString)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.modal_is::<ConflictsDialog>() {
            return;
        }
        self.toggle_conflicts_dialog(resolved, window, cx);
    }

    fn open_conflicts_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let git = self.git().clone();
        {
            let git = git.read(cx);
            if git.conflicts().is_empty() && git.repos_in_progress().is_empty() {
                return self.show_message(tr("There are no conflicts").into(), cx);
            }
        }
        self.toggle_conflicts_dialog(None, window, cx);
        self.dismiss_notifications(&["git::ResolveConflicts"], cx);
    }

    fn toggle_conflicts_dialog(
        &mut self,
        resolved: Option<(usize, SharedString)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        let merge_ws = cx.weak_entity();
        let commit_ws = cx.weak_entity();
        self.toggle_dialog(window, cx, move |_, cx| {
            ConflictsDialog::new(
                git,
                Box::new(move |repo, path: PathBuf, window, cx| {
                    merge_ws
                        .update(cx, |workspace, cx| {
                            workspace.open_merge(repo, path, window, cx)
                        })
                        .ok();
                }),
                Box::new(move |window, cx| {
                    commit_ws
                        .update(cx, |workspace, cx| {
                            workspace.show_commit_window(true, window, cx)
                        })
                        .ok();
                }),
                resolved,
                cx,
            )
        });
    }

    fn open_vcs_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anchor = Self::where_the_work_is(self, context_menu::MENU_MIN_WIDTH, window, cx);
        let active = self.active_path(cx);
        let editor = self.active_editor().map(|editor| editor.read(cx));
        let annotated = editor.is_some_and(|editor| editor.is_annotated());
        let has_selection =
            editor.is_some_and(|editor| !editor.document().selection().primary().is_empty());
        let git = self.git().clone();
        self.toggle_modal(window, cx, move |window, cx| {
            build_menu(
                &git,
                active.as_deref(),
                annotated,
                has_selection,
                window,
                cx,
            )
        });
        // A second ⌃V closed the menu: then there is nothing to place.
        self.anchor_modal(anchor);
    }

    fn open_compare_dialog(
        &mut self,
        repo: usize,
        target: String,
        with_current: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        if git.read(cx).repos().get(repo).is_none() {
            return;
        }
        self.toggle_dialog(window, cx, move |window, cx| {
            CompareDialog::new(git, repo, target, with_current, window, cx)
        });
        let Some(view) = self.modal_view::<CompareDialog>() else {
            return;
        };
        cx.subscribe_in(&view, window, |this, view, event, window, cx| {
            let CompareEvent::Working(path) = event;
            let view = view.clone();
            this.give_working_copy(
                path.clone(),
                window,
                cx,
                move |path, editor, owned, window, cx| {
                    view.update(cx, |view, cx| {
                        view.show_working(path, editor, owned, window, cx)
                    })
                },
            )
        })
        .detach();
    }

    fn open_stash_dialog(
        &mut self,
        repo: Option<usize>,
        paths: Vec<String>,
        include_untracked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        let active = self.active_path(cx);
        let repo = repo.or_else(|| git.read(cx).current_repo(active.as_deref()));
        let Some(repo) = repo else {
            let message = tr("No Git repository");
            return git.update(cx, |git, cx| {
                git.report(git::GitEvent::Message(message.into()), cx)
            });
        };
        self.toggle_dialog(window, cx, move |window, cx| {
            StashDialog::new(git, repo, paths, include_untracked, window, cx)
        });
    }
}

/// Window-level store and VCS menu actions: Commit, Push, VcsOperations, ShowDiff, Refresh,
/// ShowGitOutput, OpenCompareDiff, RollbackFile.
pub(super) fn git_store_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, _: &Commit, window, cx| this.show_commit_window(true, window, cx)),
    )
    .on_action(
        cx.listener(|this, _: &ToggleCommitWindow, window, cx| {
            this.toggle_commit_window(window, cx)
        }),
    )
    .on_action(cx.listener(|this, _: &Push, window, cx| this.open_push(window, cx)))
    .on_action(cx.listener(|this, _: &VcsOperations, window, cx| this.open_vcs_menu(window, cx)))
    .on_action(cx.listener(|this, _: &ShowDiff, window, cx| {
        if let Some(path) = this.active_path(cx) {
            this.open_diff(path, window, cx)
        }
    }))
    .on_action(
        cx.listener(|this, _: &Refresh, _, cx| this.git().update(cx, |git, cx| git.refresh(cx))),
    )
    .on_action(cx.listener(|_, action: &ShowGitOutput, window, cx| {
        // The answer doesn't matter: the dialog only shows git's output.
        drop(
            Dialog::info(action.title.clone())
                .details(action.output.clone())
                .primary(tr("OK"))
                .show(window, cx),
        );
    }))
    .on_action(cx.listener(|this, action: &OpenCompareDiff, window, cx| {
        this.open_compare(
            action.path.clone(),
            action.repo,
            action.left.clone(),
            action.right.clone(),
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, _: &RollbackFile, window, cx| {
        if let Some(path) = this.active_path(cx) {
            rollback_file(this.git().clone(), &path, window, cx);
        }
    }))
}

/// Window-level compare and stash actions.
pub(super) fn compare_and_stash_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, action: &git::CompareWithCurrent, window, cx| {
            this.open_compare_dialog(action.repo, action.name.clone(), true, window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::DiffWithWorkingTree, window, cx| {
            this.open_compare_dialog(action.repo, action.name.clone(), false, window, cx)
        }),
    )
    .on_action(cx.listener(|this, _: &git::StashChanges, window, cx| {
        this.open_stash_dialog(None, Vec::new(), false, window, cx)
    }))
    .on_action(cx.listener(|this, action: &StashSelected, window, cx| {
        this.open_stash_dialog(
            Some(action.repo),
            action.paths.clone(),
            action.untracked,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, _: &git::UnstashChanges, window, cx| this.show_stash(window, cx)))
    .on_action(cx.listener(|this, action: &git::DropStash, window, cx| {
        drop_by_oid(
            this.git().clone(),
            action.repo,
            action.oid.clone(),
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &UnstashToBranch, window, cx| {
        let git = this.git().clone();
        let repo = action.repo;
        let Some(stash) = stash_by_oid(&git, repo, &action.oid, cx) else {
            return;
        };
        this.toggle_dialog(window, cx, move |window, cx| {
            unstash_to_branch_dialog(git, repo, stash, window, cx)
        });
    }))
}

/// Window-level conflict resolution and operation-in-progress actions.
pub(super) fn conflict_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, action: &git::OpenMerge, window, cx| {
        this.open_merge(action.repo, action.path.clone(), window, cx)
    }))
    .on_action(cx.listener(|this, _: &git::ResolveConflicts, window, cx| {
        this.open_conflicts_dialog(window, cx)
    }))
    .on_action(cx.listener(|this, _: &git::ContinueOperation, window, cx| {
        let active = this.active_path(cx);
        let git = this.git().clone();
        if let Some(repo) = repo_in_progress(&git, active.as_deref(), cx) {
            let ws = cx.weak_entity();
            continue_operation(
                git,
                repo,
                move |window, cx| {
                    after_this_action(ws, window, cx, |this, window, cx| {
                        this.show_commit_window(true, window, cx)
                    });
                },
                window,
                cx,
            );
        }
    }))
    .on_action(cx.listener(|this, _: &git::AbortOperation, window, cx| {
        let active = this.active_path(cx);
        let git = this.git().clone();
        if let Some(repo) = repo_in_progress(&git, active.as_deref(), cx) {
            abort_operation(git, repo, window, cx);
        }
    }))
    .on_action(cx.listener(|this, _: &git::SkipCommit, window, cx| {
        let active = this.active_path(cx);
        let git = this.git().clone();
        if let Some(repo) = repo_in_progress(&git, active.as_deref(), cx) {
            skip_commit(git, repo, window, cx);
        }
    }))
    .on_action(
        cx.listener(|this, action: &git::ContinueRepoOperation, window, cx| {
            let git = this.git().clone();
            let ws = cx.weak_entity();
            continue_operation(
                git,
                action.repo,
                move |window, cx| {
                    after_this_action(ws, window, cx, |this, window, cx| {
                        this.show_commit_window(true, window, cx)
                    });
                },
                window,
                cx,
            );
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::AbortRepoOperation, window, cx| {
            abort_operation(this.git().clone(), action.repo, window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::SkipRepoCommit, window, cx| {
            skip_commit(this.git().clone(), action.repo, window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::DropEmptiedCommit, window, cx| {
            drop_emptied(this.git().clone(), action.repo, window, cx)
        }),
    )
}
