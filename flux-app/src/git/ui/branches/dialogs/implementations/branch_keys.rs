//! The keys of the branch dialogs and the window-level actions the workspace handles.

use gpui::{App, Context, Div, InteractiveElement, KeyBinding, actions};

use crate::git;
use crate::git::actions::NewBranchNamed;
use crate::git::ui::branches::dialogs::{
    checkout_and_rebase, checkout_ref, checkout_revision, current_repo, delete_ref, merge,
    new_branch, rebase, rename, restore_ref,
};
use crate::workspace::Workspace;

actions!(new_branch_dialog, [Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    let context = Some("NewBranchDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}

/// The flows' window-level actions: `NewBranch`, `NewBranchFrom`, `RenameBranch`,
/// `CheckoutRevision`, `CheckoutRef`, `DeleteRef`, `RestoreRef`, `MergeRef`, `RebaseOnto`,
/// `CheckoutAndRebase`.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &git::NewBranch, window, cx| {
        let Some(repo) = current_repo(this, cx) else {
            return;
        };
        let start = this
            .git()
            .read(cx)
            .current_branch(repo)
            .unwrap_or_else(|| "HEAD".into());
        new_branch(this, repo, start, None, window, cx)
    }))
    .on_action(
        cx.listener(|this, action: &git::NewBranchFrom, window, cx| {
            new_branch(this, action.repo, action.start.clone(), None, window, cx)
        }),
    )
    .on_action(cx.listener(|this, action: &NewBranchNamed, window, cx| {
        new_branch(
            this,
            action.repo,
            action.start.clone(),
            Some(action.name.clone()),
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::RenameBranch, window, cx| {
        rename(this, action.repo, action.name.clone(), window, cx)
    }))
    .on_action(cx.listener(|this, _: &git::CheckoutRevision, window, cx| {
        checkout_revision(this, window, cx)
    }))
    .on_action(cx.listener(|this, action: &git::CheckoutRef, window, cx| {
        checkout_ref(
            this,
            action.repo,
            action.name.clone(),
            action.kind,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::DeleteRef, window, cx| {
        delete_ref(
            this,
            action.repo,
            action.name.clone(),
            action.kind,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, action: &git::RestoreRef, window, cx| {
        restore_ref(this, action, window, cx)
    }))
    .on_action(cx.listener(|this, action: &git::MergeRef, window, cx| {
        merge(this, action.repo, action.name.clone(), window, cx)
    }))
    .on_action(cx.listener(|this, action: &git::RebaseOnto, window, cx| {
        rebase(this, action.repo, action.onto.clone(), window, cx)
    }))
    .on_action(
        cx.listener(|this, action: &git::CheckoutAndRebase, window, cx| {
            checkout_and_rebase(
                this,
                action.repo,
                action.branch.clone(),
                action.onto.clone(),
                window,
                cx,
            )
        }),
    )
}
