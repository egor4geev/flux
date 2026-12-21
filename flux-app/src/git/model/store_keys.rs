//! Window handlers for actions declared by the Git model.
use crate::git::actions::OpenCompareDiff;
use crate::i18n::tr;
use crate::workspace::Workspace;
use flux_git_store::actions::{
    Commit, Push, Refresh, ShowDiff, ShowGitOutput, ToggleCommitWindow, VcsOperations,
};
use gpui::{Context, Div, InteractiveElement};

/// Window-level git actions: handled by the workspace (they open its windows).
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, _: &Commit, window, cx| this.show_commit_window(true, window, cx)),
    )
    .on_action(
        cx.listener(|this, _: &ToggleCommitWindow, window, cx| {
            this.toggle_commit_window(window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, _: &Push, window, cx| crate::git::push_dialog::open(this, window, cx)),
    )
    .on_action(cx.listener(|this, _: &VcsOperations, window, cx| {
        crate::git::vcs_menu::open(this, window, cx)
    }))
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
            crate::base::dialog::Dialog::info(action.title.clone())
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
}
