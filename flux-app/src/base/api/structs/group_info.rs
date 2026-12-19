//! A notification group as Settings list it (`base::notification_center`).

use gpui::SharedString;

use crate::base::notification_center::{Display, NotificationGroup};

/// A group as Settings list it: its title and the display it has until the user picks one.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupInfo {
    pub group: NotificationGroup,
    pub title: SharedString,
    pub default_display: Display,
}
