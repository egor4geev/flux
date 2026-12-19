//! The keys of the stash panel and dialog, opening the dialog, the window-level actions.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, Window, actions};

use crate::git;
use crate::git::actions::{StashSelected, UnstashToBranch};
use crate::git::ui::stash::{StashDialog, drop_by_oid, unstash_to_branch};
use crate::i18n::tr;
use crate::workspace::Workspace;

// The list (context "StashList").
actions!(
    stash_panel,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        Expand,
        Collapse,
        /// ↵: the diff of the selected file; on a stash, its files.
        Open,
        /// Applies the selected stash and keeps it.
        Apply,
        /// Applies the selected stash and drops it.
        Pop,
        /// A new branch from the selected stash.
        UnstashAsBranch,
        /// Drops the selected stash, after a question.
        Drop,
        /// Drops every stash of the selected stash's repository, after a question.
        Clear,
        Refresh,
        ShowContextMenu,
        Cancel,
    ]
);

// The Stash Changes dialog (context "StashDialog"): ↑↓ choose the repository.
actions!(stash_dialog, [Confirm, Dismiss, NextRepo, PreviousRepo]);

pub fn init(cx: &mut App) {
    let list = Some("StashList");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, list),
            KeyBinding::new("up", SelectPrevious, list),
            KeyBinding::new("home", SelectFirst, list),
            KeyBinding::new("end", SelectLast, list),
            KeyBinding::new("right", Expand, list),
            KeyBinding::new("left", Collapse, list),
            KeyBinding::new("enter", Open, list),
            // As Delete in the Stash tab of JetBrains IDEs.
            KeyBinding::new("backspace", Drop, list),
            KeyBinding::new("delete", Drop, list),
            KeyBinding::new("cmd-backspace", Drop, list),
            KeyBinding::new("shift-f10", ShowContextMenu, list),
            KeyBinding::new("escape", Cancel, list),
        ],
    );
    let dialog = Some("StashDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, dialog),
            KeyBinding::new("escape", Dismiss, dialog),
            KeyBinding::new("down", NextRepo, dialog),
            KeyBinding::new("up", PreviousRepo, dialog),
        ],
    );
}

/// Opens the Stash Changes dialog: for `repo` (`None` — the active file's repository) and `paths`
/// (empty — every change).
fn open_dialog(
    workspace: &mut Workspace,
    repo: Option<usize>,
    paths: Vec<String>,
    include_untracked: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let active = workspace.active_path(cx);
    let repo = repo.or_else(|| git.read(cx).current_repo(active.as_deref()));
    let Some(repo) = repo else {
        let message = tr("No Git repository");
        return git.update(cx, |git, cx| {
            git.report(git::GitEvent::Message(message.into()), cx)
        });
    };
    workspace.toggle_dialog(window, cx, move |window, cx| {
        StashDialog::new(git, repo, paths, include_untracked, window, cx)
    });
}

/// The window-level actions: `StashChanges` (the dialog), `StashSelected` (the dialog for the
/// commit window's selection), `UnstashChanges` (the Stash tab), `DropStash` (with the question),
/// `UnstashToBranch` (the name dialog).
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &git::StashChanges, window, cx| {
        open_dialog(this, None, Vec::new(), false, window, cx)
    }))
    .on_action(cx.listener(|this, action: &StashSelected, window, cx| {
        open_dialog(
            this,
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
        unstash_to_branch(this, action, window, cx)
    }))
}
