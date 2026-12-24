use gpui::{Context, Div, prelude::*};

use crate::workspace::{NewProject, Workspace};

/// The command, registered on the window's root.
pub(in crate::workspace) fn new_project_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &NewProject, window, cx| this.new_project(window, cx)))
}
