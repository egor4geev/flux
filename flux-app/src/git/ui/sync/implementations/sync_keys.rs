//! The keys of updating, pulling and fetching, and the window-level actions.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, actions};

use crate::git;
use crate::git::ui::sync::{fetch_all, open_pull, pull_ref, update_branch, update_project};
use crate::workspace::Workspace;

actions!(git_sync, [Confirm, Dismiss, SelectNext, SelectPrevious]);

pub fn init(cx: &mut App) {
    let update = Some("UpdateDialog");
    let pull = Some("PullDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, update),
            KeyBinding::new("escape", Dismiss, update),
            KeyBinding::new("down", SelectNext, update),
            KeyBinding::new("up", SelectPrevious, update),
            KeyBinding::new("enter", Confirm, pull),
            KeyBinding::new("cmd-enter", Confirm, pull),
            KeyBinding::new("escape", Dismiss, pull),
            KeyBinding::new("down", SelectNext, pull),
            KeyBinding::new("up", SelectPrevious, pull),
        ],
    );
}

/// The window-level actions: `UpdateProject`, `Pull`, `Fetch`, `PullRef`, `UpdateBranch`,
/// `PushBranch`.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &git::UpdateProject, window, cx| {
        update_project(this, None, window, cx)
    }))
    .on_action(cx.listener(|this, _: &git::Pull, window, cx| open_pull(this, window, cx)))
    .on_action(cx.listener(|this, _: &git::Fetch, window, cx| fetch_all(this, window, cx)))
    .on_action(
        cx.listener(|this, action: &git::PullRef, window, cx| pull_ref(this, action, window, cx)),
    )
    .on_action(cx.listener(|this, action: &git::UpdateBranch, window, cx| {
        update_branch(this, action, window, cx)
    }))
    .on_action(cx.listener(|this, action: &git::PushBranch, window, cx| {
        crate::git::push_dialog::open_for_branch(this, action.repo, action.name.clone(), window, cx)
    }))
}
