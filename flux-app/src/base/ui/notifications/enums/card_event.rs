use crate::base::notification_center::NotificationId;

/// What the user did to a card; the center marks the entry read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardEvent {
    /// Closed with ×.
    Closed(NotificationId),
    /// One of its actions was run (the card closed).
    ActionRun(NotificationId),
}
