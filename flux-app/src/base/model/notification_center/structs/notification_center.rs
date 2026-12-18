use gpui::Entity;

use crate::base::model::notification_center::{Entry, NotificationId};
use crate::base::notifications::Notifications;

/// The journal and the cards of a window.
pub struct NotificationCenter {
    pub(in crate::base::model::notification_center) entries: Vec<Entry>,
    pub(in crate::base::model::notification_center) cards: Entity<Notifications>,
    pub(in crate::base::model::notification_center) next_id: NotificationId,
    /// Do Not Disturb as last seen: turning it on closes the cards.
    pub(in crate::base::model::notification_center) do_not_disturb: bool,
    /// The Notifications window is shown: as in JetBrains, no cards while the journal is in sight.
    pub(in crate::base::model::notification_center) journal_in_sight: bool,
}
