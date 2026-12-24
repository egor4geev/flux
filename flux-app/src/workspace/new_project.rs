//! "Start a New Project": the command, the form over the window, and what the window does with it.

use gpui::{Context, Div, Window, prelude::*};

use super::{NewProject, Workspace};
use crate::project::new_project::NewProjectForm;

/// The command, registered on the window's root.
pub(super) fn new_project_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &NewProject, window, cx| this.new_project(window, cx)))
}

impl Workspace {
    /// The form over the window; while it is open, the command closes it.
    pub(super) fn new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_dialog(window, cx, |_, cx| NewProjectForm::new(cx));
    }
}
