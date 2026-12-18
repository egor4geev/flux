use std::time::Instant;

use gpui::{SharedString, Task};

use crate::base::notification_center::NotificationId;
use crate::base::ui::notifications::{CardLife, Notification};

pub(in crate::base::ui::notifications) struct Shown {
    pub(in crate::base::ui::notifications) id: NotificationId,
    pub(in crate::base::ui::notifications) notification: Notification,
    /// The group's name over the title (a plugin's cards say whose they are).
    pub(in crate::base::ui::notifications) source: Option<SharedString>,
    pub(in crate::base::ui::notifications) life: CardLife,
    pub(in crate::base::ui::notifications) _timer: Option<Task<()>>,
    /// The card has been on screen: one pushed out before it ever was (a burst of notifications)
    /// has nothing to slide out.
    pub(in crate::base::ui::notifications) drawn: bool,
    /// When the card last changed in place: its kind (the icon fades in anew), its text (fades in
    /// anew, unless it is a live one — [`LIVE_TEXT`](crate::base::ui::notifications::implementations::shown::LIVE_TEXT)).
    pub(in crate::base::ui::notifications) kind_changed: Option<Instant>,
    pub(in crate::base::ui::notifications) text_changed: Option<Instant>,
    /// When its text last changed, faded or not.
    pub(in crate::base::ui::notifications) text_at: Option<Instant>,
}
