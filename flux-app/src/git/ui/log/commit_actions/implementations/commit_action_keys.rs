//! The keys of the operations on commits, and the window-level actions the workspace handles.

use gpui::prelude::*;
use gpui::{App, ClipboardItem, Context, Div, KeyBinding, actions};

use crate::git;
use crate::git::actions::{CopyRevisionNumber, OpenCommitFile};
use crate::git::ui::log::commit_actions::{apply, new_tag, open_reset, skip_actions, undo_commit};
use crate::workspace::Workspace;

actions!(reset_dialog, [Confirm, Dismiss, SelectNext, SelectPrevious]);

pub fn init(cx: &mut App) {
    let context = Some("ResetDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
        ],
    );
}

/// The window-level actions of commits: `CheckoutCommit`, `NewTagAt`, `CherryPick`,
/// `RevertCommits`, `ResetToCommit`, `UndoCommit`, `CopyRevisionNumber`, `OpenCommitFile`.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    let root = root
        .on_action(
            cx.listener(|this, action: &git::CheckoutCommit, window, cx| {
                crate::git::branch_dialogs::checkout_detached(
                    this,
                    action.repo,
                    action.oid.clone(),
                    window,
                    cx,
                )
            }),
        )
        .on_action(cx.listener(|this, action: &git::NewTagAt, window, cx| {
            new_tag(this, action.repo, action.oid.clone(), window, cx)
        }))
        .on_action(cx.listener(|this, action: &git::CherryPick, window, cx| {
            apply(this, action.repo, action.oids.clone(), false, window, cx)
        }))
        .on_action(
            cx.listener(|this, action: &git::RevertCommits, window, cx| {
                apply(this, action.repo, action.oids.clone(), true, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &git::ResetToCommit, window, cx| {
                open_reset(this, action.repo, action.oid.clone(), window, cx)
            }),
        )
        .on_action(cx.listener(|this, action: &git::UndoCommit, window, cx| {
            undo_commit(this, action.repo, action.oid.clone(), window, cx)
        }))
        .on_action(cx.listener(|_, action: &CopyRevisionNumber, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(action.oids.join("\n")))
        }))
        .on_action(cx.listener(|this, action: &OpenCommitFile, window, cx| {
            this.open_file(action.path.clone(), true, window, cx)
        }));
    skip_actions(root, cx)
}
