use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, actions};

use crate::project::ui::popup::open;
use crate::workspace::Workspace;

actions!(
    project_popup,
    [
        SelectNext,
        SelectPrevious,
        Confirm,
        /// ⌥↵: the selected project in a new window.
        ConfirmInNewWindow,
        /// ⌫: the selected project leaves the recent projects.
        Remove,
        Dismiss,
    ]
);

// In the window's namespace: the palette shows it as "Workspace: Recent Projects".
actions!(workspace, [RecentProjects]);

pub fn init(cx: &mut App) {
    let popup = Some("ProjectPopup");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, popup),
            KeyBinding::new("up", SelectPrevious, popup),
            KeyBinding::new("ctrl-n", SelectNext, popup),
            KeyBinding::new("ctrl-p", SelectPrevious, popup),
            KeyBinding::new("enter", Confirm, popup),
            KeyBinding::new("alt-enter", ConfirmInNewWindow, popup),
            KeyBinding::new("backspace", Remove, popup),
            KeyBinding::new("delete", Remove, popup),
            KeyBinding::new("escape", Dismiss, popup),
        ],
    );
}

/// The popup's window-level action: Recent Projects from the palette.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &RecentProjects, window, cx| open(this, window, cx)))
}
