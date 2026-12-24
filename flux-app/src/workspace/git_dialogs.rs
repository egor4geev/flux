//! Window-level Git actions and dialog openers for branches, sync (update/pull/fetch), log commit
//! actions, and interactive rebase.

use gpui::prelude::*;
use gpui::{AnyElement, App, ClipboardItem, Context, Div, Pixels, Point, WeakEntity, Window};

use super::Workspace;
use crate::frame::title_bar::branch_chip;
use crate::git;
use crate::git::actions::{
    CopyRevisionNumber, InteractiveRebaseOnto, NewBranchNamed, OpenCommitFile, SkipApplied,
};
use crate::git::branch_dialogs::{
    MergeDialog, NewBranchDialog, RebaseOntoDialog, checkout_and_rebase, checkout_detached,
    checkout_ref, checkout_revision_dialog, choose_merge, choose_rebase, current_repo, delete_ref,
    initial_branch_name, rename_dialog, restore_ref,
};
use crate::git::branches_popup::{BranchesPopup, WIDTH as BRANCHES_WIDTH, place};
use crate::git::log_actions::{ResetDialog, apply, new_tag_dialog, run_skip_applied, undo_commit};
use crate::git::rebase_dialog::{
    Loaded, MessageDialog, RebaseDialog, drop_commits, edit_message, meld, open_interactive,
    open_interactive_onto,
};
use crate::git::sync::{
    PullDialog, UpdateDialog, fetch_all, pull_ref, update_branch, update_project,
};
use crate::i18n::tr;

impl Workspace {
    /// Opens the branches popup (or closes it when open) at `anchor`, or where the work is.
    pub(super) fn open_branches_popup(
        &mut self,
        anchor: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        let anchor =
            anchor.unwrap_or_else(|| Self::where_the_work_is(self, BRANCHES_WIDTH, window, cx));
        let anchor = place(anchor, window.viewport_size());
        let active = self.active_path(cx);
        let current_repo = git.read(cx).current_repo(active.as_deref());
        self.toggle_modal(window, cx, move |window, cx| {
            BranchesPopup::new(git, current_repo, anchor, window, cx)
        });
        // A second ⇧⌘B closed the popup: then there is nothing to place.
        self.anchor_modal(anchor);
    }

    /// Title-bar branch chip for the active file's repository; `label_width` — the longest name.
    pub(super) fn render_branch_chip(
        &self,
        label_width: Option<f32>,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let active = self.active_path(cx);
        let is_open_ws = cx.weak_entity();
        let open_ws = cx.weak_entity();
        branch_chip(
            self.git().read(cx),
            active.as_deref(),
            label_width,
            move |cx| {
                is_open_ws
                    .upgrade()
                    .is_some_and(|workspace| workspace.read(cx).modal_is::<BranchesPopup>())
            },
            move |anchor, window, cx| {
                open_ws
                    .update(cx, |workspace, cx| {
                        workspace.open_branches_popup(anchor, window, cx)
                    })
                    .ok();
            },
            cx,
        )
    }

    fn open_new_branch_dialog(
        &mut self,
        repo: usize,
        start: String,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        if git.read(cx).repos().get(repo).is_none() {
            return self.show_message(tr("No Git repository").into(), cx);
        }
        let initial = initial_branch_name(git.read(cx), repo, &start, name);
        self.toggle_dialog(window, cx, move |window, cx| {
            NewBranchDialog::new(git, repo, start, &initial, window, cx)
        });
    }

    /// What the branch brings is read first; the window then asks how to merge it.
    fn open_merge_dialog(
        &mut self,
        repo: usize,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        let ws = cx.weak_entity();
        let (dialog_git, merged) = (git.clone(), name.clone());
        let open = move |into, commits, window: &mut Window, cx: &mut App| {
            after_this_action(ws, window, cx, move |this, window, cx| {
                this.toggle_dialog(window, cx, move |_, cx| {
                    MergeDialog::new(dialog_git, repo, merged, into, commits, cx)
                });
            })
        };
        choose_merge(git, repo, name, open, window, cx);
    }

    /// The branch's own commits are read first; the window shows what moves.
    fn open_rebase_dialog(
        &mut self,
        repo: usize,
        onto: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        let ws = cx.weak_entity();
        let (dialog_git, base) = (git.clone(), onto.clone());
        let open = move |branch, commits, window: &mut Window, cx: &mut App| {
            after_this_action(ws, window, cx, move |this, window, cx| {
                this.toggle_dialog(window, cx, move |_, cx| {
                    RebaseOntoDialog::new(dialog_git, repo, branch, base, commits, cx)
                });
            })
        };
        choose_rebase(git, repo, onto, open, window, cx);
    }

    fn open_pull_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let git = self.git().clone();
        if git.read(cx).repos().is_empty() {
            let message = tr("No Git repository");
            return git.update(cx, |git, cx| {
                git.report(git::GitEvent::Message(message.into()), cx)
            });
        }
        let active = self.active_path(cx);
        let repo = git.read(cx).current_repo(active.as_deref()).unwrap_or(0);
        self.toggle_dialog(window, cx, move |window, cx| {
            PullDialog::new(git, repo, window, cx)
        });
    }

    fn open_update_dialog(
        &mut self,
        repos: Vec<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        self.toggle_dialog(window, cx, move |_, cx| UpdateDialog::new(git, repos, cx));
    }

    fn open_reset_dialog(
        &mut self,
        repo: usize,
        oid: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let git = self.git().clone();
        let branch = {
            let store = git.read(cx);
            if store.repos().get(repo).is_none() {
                return;
            }
            store
                .current_branch(repo)
                .unwrap_or_else(|| tr("HEAD").to_string())
        };
        self.toggle_dialog(window, cx, move |_, cx| {
            ResetDialog::new(git, repo, oid, branch, cx)
        });
    }
}

/// Window-level branch popup and branch operation actions.
pub(super) fn branch_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    let root = branch_dialog_actions(root, cx);
    branch_ref_actions(root, cx)
}

fn branch_dialog_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, _: &git::Branches, window, cx| {
            this.open_branches_popup(None, window, cx)
        }),
    )
    .on_action(cx.listener(|this, _: &git::NewBranch, window, cx| {
        let active = this.active_path(cx);
        let git = this.git().clone();
        let Some(repo) = current_repo(&git, active.as_deref(), cx) else {
            return;
        };
        let start = git
            .read(cx)
            .current_branch(repo)
            .unwrap_or_else(|| "HEAD".into());
        this.open_new_branch_dialog(repo, start, None, window, cx);
    }))
    .on_action(
        cx.listener(|this, action: &git::NewBranchFrom, window, cx| {
            this.open_new_branch_dialog(action.repo, action.start.clone(), None, window, cx)
        }),
    )
    .on_action(cx.listener(|this, action: &NewBranchNamed, window, cx| {
        this.open_new_branch_dialog(
            action.repo,
            action.start.clone(),
            Some(action.name.clone()),
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::RenameBranch, window, cx| {
        let git = this.git().clone();
        let (repo, name) = (action.repo, action.name.clone());
        this.toggle_dialog(window, cx, move |window, cx| {
            rename_dialog(git, repo, name, window, cx)
        });
    }))
    .on_action(cx.listener(|this, _: &git::CheckoutRevision, window, cx| {
        let active = this.active_path(cx);
        let git = this.git().clone();
        let Some(repo) = current_repo(&git, active.as_deref(), cx) else {
            return;
        };
        this.toggle_dialog(window, cx, move |window, cx| {
            checkout_revision_dialog(git, repo, window, cx)
        });
    }))
}

fn branch_ref_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, action: &git::CheckoutRef, window, cx| {
        checkout_ref(
            this.git().clone(),
            action.repo,
            action.name.clone(),
            action.kind,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::DeleteRef, window, cx| {
        delete_ref(
            this.git().clone(),
            action.repo,
            action.name.clone(),
            action.kind,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::RestoreRef, window, cx| {
        restore_ref(
            this.git().clone(),
            action.repo,
            action.name.clone(),
            action.oid.clone(),
            action.kind,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::MergeRef, window, cx| {
        this.open_merge_dialog(action.repo, action.name.clone(), window, cx)
    }))
    .on_action(cx.listener(|this, action: &git::RebaseOnto, window, cx| {
        this.open_rebase_dialog(action.repo, action.onto.clone(), window, cx)
    }))
    .on_action(
        cx.listener(|this, action: &git::CheckoutAndRebase, window, cx| {
            checkout_and_rebase(
                this.git().clone(),
                action.repo,
                action.branch.clone(),
                action.onto.clone(),
                window,
                cx,
            )
        }),
    )
}

/// Runs `act` on the workspace once the action that is running is over. Until then the workspace is on
/// loan to that action: a Git function the action calls can't update it, gpui panics.
pub(super) fn after_this_action(
    workspace: WeakEntity<Workspace>,
    window: &Window,
    cx: &mut App,
    act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    window.defer(cx, move |window, cx| {
        workspace
            .update(cx, |workspace, cx| act(workspace, window, cx))
            .ok();
    });
}

/// Window-level sync actions: Update Project, Pull, Fetch, PullRef, UpdateBranch, PushBranch.
pub(super) fn sync_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &git::UpdateProject, window, cx| {
        let git = this.git().clone();
        let ws = cx.weak_entity();
        update_project(
            git,
            None,
            move |repos, window, cx| {
                after_this_action(ws, window, cx, |this, window, cx| {
                    this.open_update_dialog(repos, window, cx)
                });
            },
            window,
            cx,
        );
    }))
    .on_action(cx.listener(|this, _: &git::Pull, window, cx| this.open_pull_dialog(window, cx)))
    .on_action(
        cx.listener(|this, _: &git::Fetch, window, cx| fetch_all(this.git().clone(), window, cx)),
    )
    .on_action(cx.listener(|this, action: &git::PullRef, window, cx| {
        pull_ref(
            this.git().clone(),
            action.repo,
            &action.name,
            action.rebase,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::UpdateBranch, window, cx| {
        let git = this.git().clone();
        let ws = cx.weak_entity();
        update_branch(
            git,
            action.repo,
            action.name.clone(),
            move |repos, window, cx| {
                after_this_action(ws, window, cx, |this, window, cx| {
                    this.open_update_dialog(repos, window, cx)
                });
            },
            window,
            cx,
        );
    }))
    .on_action(cx.listener(|this, action: &git::PushBranch, window, cx| {
        this.open_push_for_branch(action.repo, action.name.clone(), window, cx)
    }))
}

/// Window-level commit and interactive-rebase actions.
pub(super) fn commit_and_rebase_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, action: &git::CheckoutCommit, window, cx| {
            checkout_detached(
                this.git().clone(),
                action.repo,
                action.oid.clone(),
                window,
                cx,
            )
        }),
    )
    .on_action(cx.listener(|this, action: &git::NewTagAt, window, cx| {
        let git = this.git().clone();
        if git.read(cx).repos().get(action.repo).is_none() {
            return;
        }
        let (repo, oid) = (action.repo, action.oid.clone());
        this.toggle_dialog(window, cx, move |window, cx| {
            new_tag_dialog(git, repo, oid, window, cx)
        });
    }))
    .on_action(cx.listener(|this, action: &git::CherryPick, window, cx| {
        apply(
            this.git().clone(),
            action.repo,
            action.oids.clone(),
            false,
            window,
            cx,
        )
    }))
    .on_action(
        cx.listener(|this, action: &git::RevertCommits, window, cx| {
            apply(
                this.git().clone(),
                action.repo,
                action.oids.clone(),
                true,
                window,
                cx,
            )
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::ResetToCommit, window, cx| {
            this.open_reset_dialog(action.repo, action.oid.clone(), window, cx)
        }),
    )
    .on_action(cx.listener(|this, action: &git::UndoCommit, window, cx| {
        let git = this.git().clone();
        let ws = cx.weak_entity();
        undo_commit(
            git,
            action.repo,
            action.oid.clone(),
            move |message, window, cx| {
                ws.update(cx, |this, cx| {
                    let panel = this.commit_panel(window, cx);
                    panel.update(cx, |panel, cx| panel.set_message(&message, cx));
                })
                .ok();
            },
            window,
            cx,
        );
    }))
    .on_action(cx.listener(|_, action: &CopyRevisionNumber, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(action.oids.join("\n")))
    }))
    .on_action(cx.listener(|this, action: &OpenCommitFile, window, cx| {
        this.open_file(action.path.clone(), true, window, cx)
    }))
    .on_action(
        cx.listener(|this, action: &git::actions::OpenSource, window, cx| {
            this.open_location(action.location.clone(), true, window, cx)
        }),
    )
    .on_action(cx.listener(|this, action: &SkipApplied, window, cx| {
        run_skip_applied(this.git().clone(), action.repo, action.revert, window, cx)
    }))
    .map(|root| rebase_actions(root, cx))
}

/// Opens the interactive rebase of a repository once its commits are read.
fn plan_opener(
    repo: usize,
    cx: &mut Context<Workspace>,
) -> impl FnOnce(String, Loaded, &mut Window, &mut App) + 'static {
    let ws = cx.weak_entity();
    move |branch, loaded, window, cx| {
        ws.update(cx, |this, cx| {
            let git = this.git().clone();
            this.toggle_dialog(window, cx, move |window, cx| {
                RebaseDialog::new(git, repo, branch, loaded, window, cx)
            });
        })
        .ok();
    }
}

fn rebase_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, action: &git::InteractiveRebase, window, cx| {
            let git = this.git().clone();
            let repo = action.repo;
            let open_plan = plan_opener(repo, cx);
            open_interactive(git, repo, action.oid.clone(), open_plan, window, cx);
        }),
    )
    .on_action(
        cx.listener(|this, action: &InteractiveRebaseOnto, window, cx| {
            let git = this.git().clone();
            let repo = action.repo;
            let open_plan = plan_opener(repo, cx);
            open_interactive_onto(git, repo, action.onto.clone(), open_plan, window, cx);
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::EditCommitMessage, window, cx| {
            let git = this.git().clone();
            let ws = cx.weak_entity();
            edit_message(
                git,
                action.repo,
                action.oid.clone(),
                move |subtitle, message, on_confirm, window, cx| {
                    ws.update(cx, |this, cx| {
                        this.toggle_dialog(window, cx, move |window, cx| {
                            MessageDialog::new(
                                tr("Edit Commit Message"),
                                subtitle,
                                &message,
                                tr("OK"),
                                window,
                                cx,
                            )
                            .on_confirm(on_confirm)
                        });
                    })
                    .ok();
                },
                window,
                cx,
            );
        }),
    )
    .on_action(cx.listener(|this, action: &git::MeldCommits, window, cx| {
        let git = this.git().clone();
        let ws = cx.weak_entity();
        meld(
            git,
            action.clone(),
            move |title, subtitle, joined, on_confirm, window, cx| {
                ws.update(cx, |this, cx| {
                    this.toggle_dialog(window, cx, move |window, cx| {
                        MessageDialog::new(title, subtitle, &joined, tr("Squash"), window, cx)
                            .on_confirm(on_confirm)
                    });
                })
                .ok();
            },
            window,
            cx,
        );
    }))
    .on_action(cx.listener(|this, action: &git::DropCommits, window, cx| {
        drop_commits(
            this.git().clone(),
            action.repo,
            action.oids.clone(),
            window,
            cx,
        )
    }))
}
