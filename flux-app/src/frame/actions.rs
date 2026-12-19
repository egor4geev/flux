//! The action for filtering the Notifications tool window.

use gpui::Action;

use crate::base::notification_center::NotificationGroup;

/// Shows the notifications of one group, or of all (`None`).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = notifications_panel, no_json)]
pub struct SetFilter {
    pub group: Option<NotificationGroup>,
}
