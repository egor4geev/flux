use std::collections::HashSet;
use std::time::Instant;

use gpui::{Entity, FocusHandle, ScrollHandle, Subscription};

use crate::base::components as ui;
use crate::base::motion::Leaving;
use crate::base::notification_center::{NotificationCenter, NotificationGroup, NotificationId};
use crate::frame::ui::notifications_panel::{Menu, Removed};

pub struct NotificationsPanel {
    pub(in crate::frame::ui::notifications_panel) center: Entity<NotificationCenter>,
    pub(in crate::frame::ui::notifications_panel) width: ui::RightIslandWidth,
    pub(in crate::frame::ui::notifications_panel) focus_handle: FocusHandle,
    /// The window is shown: what arrives is read at once.
    pub(in crate::frame::ui::notifications_panel) visible: bool,
    /// Unread when the window was shown, or arrived while it is shown: highlighted until it hides.
    pub(in crate::frame::ui::notifications_panel) fresh: HashSet<NotificationId>,
    pub(in crate::frame::ui::notifications_panel) selected: Option<NotificationId>,
    pub(in crate::frame::ui::notifications_panel) filter: Option<NotificationGroup>,
    pub(in crate::frame::ui::notifications_panel) scroll: ScrollHandle,
    pub(in crate::frame::ui::notifications_panel) resizing: bool,
    pub(in crate::frame::ui::notifications_panel) menu: Option<Menu>,
    /// Rows removed from the journal, on their way out.
    pub(in crate::frame::ui::notifications_panel) leaving: Vec<Leaving<Removed>>,
    /// The list changed as a whole (another filter, the last rows gone): it fades in from then.
    pub(in crate::frame::ui::notifications_panel) list_in: Option<Instant>,
    pub(in crate::frame::ui::notifications_panel) _subscription: Subscription,
}
