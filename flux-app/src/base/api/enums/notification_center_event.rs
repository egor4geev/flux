//! What the notification center tells its subscribers (`base::notification_center`).

pub enum NotificationCenterEvent {
    /// A notification was added, changed, read, expired or removed.
    Changed,
}
