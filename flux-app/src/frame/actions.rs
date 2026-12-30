//! The actions of the window frame: the Notifications tool window, the start page, the status in Flux.

use gpui::{Action, actions};
use std::path::PathBuf;

use crate::base::notification_center::NotificationGroup;

actions!(
    membership,
    [
        /// ↵ in a field of the status in Flux.
        ConfirmMembership,
    ]
);

/// Shows the notifications of one group, or of all (`None`).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = notifications_panel, no_json)]
pub struct SetFilter {
    pub group: Option<NotificationGroup>,
}

/// The start page's menus: the project of the task (`None` — without one).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = start_page, no_json)]
pub struct ChooseTaskProject(pub Option<PathBuf>);

/// The agent of the task, by its id.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = start_page, no_json)]
pub struct ChooseTaskAgent(pub String);

/// The mode of the task, by its id.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = start_page, no_json)]
pub struct ChooseTaskMode(pub String);

/// A project of the start page's list, in a window of its own.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = start_page, no_json)]
pub struct OpenInNewWindow(pub PathBuf);

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = start_page, no_json)]
pub struct RevealProject(pub PathBuf);

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = start_page, no_json)]
pub struct PinProject {
    pub root: PathBuf,
    pub pinned: bool,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = start_page, no_json)]
pub struct ForgetProject(pub PathBuf);
