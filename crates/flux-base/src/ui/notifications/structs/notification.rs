use gpui::{Action, SharedString};

use crate::notification_center::NotificationGroup;
use crate::ui::notifications::{NotificationKind, Progress};

/// A notification: a title, an optional body, links that dispatch actions.
pub struct Notification {
    pub kind: NotificationKind,
    pub title: SharedString,
    pub body: Option<SharedString>,
    pub actions: Vec<(SharedString, Box<dyn Action>)>,
    /// Stays until closed (errors are sticky by default; a warning about something the window
    /// shows anyway — conflicts in their dialog — goes away like the rest).
    pub sticky: bool,
    /// Only recorded, no card: the window says it itself (the strip over a file whose language
    /// server stopped).
    pub quiet: bool,
    /// Who tells: the group's display setting decides where the notification shows.
    pub group: NotificationGroup,
    /// A task in progress: its card stays until the progress is cleared (`None`).
    pub progress: Option<Progress>,
}
