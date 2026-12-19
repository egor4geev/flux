//! The keys of the conflicts dialog, opening it, the window-level actions the workspace handles.

use gpui::{App, Context, Div, InteractiveElement, KeyBinding, Window, actions};

use crate::git;
use crate::git::ui::conflicts::{
    ConflictsDialog, abort_operation, continue_operation, repo_in_progress, skip_commit,
};
use crate::i18n::tr;
use crate::workspace::Workspace;

actions!(
    conflicts_dialog,
    [
        SelectNext,
        SelectPrevious,
        ExtendNext,
        ExtendPrevious,
        MergeSelected,
        AcceptLeftColumn,
        AcceptRightColumn,
        Dismiss,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("ConflictsDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("shift-down", ExtendNext, context),
            KeyBinding::new("shift-up", ExtendPrevious, context),
            KeyBinding::new("enter", MergeSelected, context),
            // The first letters of Accept Yours / Accept Theirs (the left and right columns).
            KeyBinding::new("alt-y", AcceptLeftColumn, context),
            KeyBinding::new("alt-t", AcceptRightColumn, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}

/// Opens the Conflicts dialog (or closes it, when open).
pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let git = workspace.git().clone();
    {
        let git = git.read(cx);
        if git.conflicts().is_empty() && git.repos_in_progress().is_empty() {
            return workspace.show_message(tr("There are no conflicts").into(), cx);
        }
    }
    let this = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        ConflictsDialog::new(git, this, window, cx)
    });
    workspace.dismiss_notifications(&["git::ResolveConflicts"], cx);
}

/// An operation of the window stopped on conflicts (a merge, a rebase, an unstash): the Conflicts
/// dialog opens right away, as in JetBrains IDEs (an open one just follows the status).
pub fn show_conflicts(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if workspace.modal_is::<ConflictsDialog>() {
        return;
    }
    let git = workspace.git().clone();
    let this = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        ConflictsDialog::new(git, this, window, cx)
    });
}

/// The window-level actions: `ResolveConflicts`, `ContinueOperation`, `AbortOperation`,
/// `SkipCommit`, `ContinueRepoOperation`, `AbortRepoOperation`, `SkipRepoCommit`, `OpenMerge`.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, action: &git::OpenMerge, window, cx| {
        this.open_merge(action.repo, action.path.clone(), window, cx)
    }))
    .on_action(cx.listener(|this, _: &git::ResolveConflicts, window, cx| open(this, window, cx)))
    .on_action(cx.listener(|this, _: &git::ContinueOperation, window, cx| {
        if let Some(repo) = repo_in_progress(this, cx) {
            continue_operation(this, repo, window, cx)
        }
    }))
    .on_action(cx.listener(|this, _: &git::AbortOperation, window, cx| {
        if let Some(repo) = repo_in_progress(this, cx) {
            abort_operation(this, repo, window, cx)
        }
    }))
    .on_action(cx.listener(|this, _: &git::SkipCommit, window, cx| {
        if let Some(repo) = repo_in_progress(this, cx) {
            skip_commit(this, repo, window, cx)
        }
    }))
    .on_action(
        cx.listener(|this, action: &git::ContinueRepoOperation, window, cx| {
            continue_operation(this, action.repo, window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::AbortRepoOperation, window, cx| {
            abort_operation(this, action.repo, window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::SkipRepoCommit, window, cx| {
            skip_commit(this, action.repo, window, cx)
        }),
    )
}
