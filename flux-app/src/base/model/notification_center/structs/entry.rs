use std::time::SystemTime;

use crate::base::model::notification_center::NotificationId;
use crate::base::notifications::Notification;

/// A notification in the journal.
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: NotificationId,
    pub at: SystemTime,
    pub notification: Notification,
    pub read: bool,
    /// Its actions no longer apply ("Continue Rebase" after the rebase is over): shown disabled.
    pub expired: bool,
}
