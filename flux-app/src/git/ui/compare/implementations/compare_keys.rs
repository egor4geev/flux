//! The keys of the compare dialog, opening it, the window-level actions the workspace handles.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, Window, actions};

use crate::git;
use crate::git::ui::compare::CompareDialog;
use crate::workspace::Workspace;

actions!(
    compare_dialog,
    [
        SelectNext,
        SelectPrevious,
        FocusFiles,
        FocusCommits,
        SwitchTab,
        OpenDiff,
        Dismiss
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("CompareDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("right", FocusFiles, context),
            KeyBinding::new("left", FocusCommits, context),
            KeyBinding::new("tab", SwitchTab, context),
            KeyBinding::new("enter", OpenDiff, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}

/// The dialog's window-level actions: `CompareWithCurrent`, `DiffWithWorkingTree`.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, action: &git::CompareWithCurrent, window, cx| {
            open(this, action.repo, action.name.clone(), true, window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::DiffWithWorkingTree, window, cx| {
            open(this, action.repo, action.name.clone(), false, window, cx)
        }),
    )
}

fn open(
    workspace: &mut Workspace,
    repo: usize,
    target: String,
    with_current: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    if git.read(cx).repos().get(repo).is_none() {
        return;
    }
    workspace.toggle_dialog(window, cx, move |_, cx| {
        CompareDialog::new(git, repo, target, with_current, cx)
    });
}
