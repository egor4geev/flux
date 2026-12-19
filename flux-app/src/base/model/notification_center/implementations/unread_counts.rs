//! The unread notifications: how many, and the worst kind.

use crate::base::model::notification_center::Entry;
use crate::base::notifications::NotificationKind;

/// How many entries are unread.
pub fn unread(entries: &[Entry]) -> usize {
    entries.iter().filter(|entry| !entry.read).count()
}

/// The most severe kind among the unread entries (the counter's color: an unread error is red).
pub fn unread_kind(entries: &[Entry]) -> Option<NotificationKind> {
    entries
        .iter()
        .filter(|entry| !entry.read)
        .map(|entry| entry.notification.kind)
        .max_by_key(|kind| severity(*kind))
}

fn severity(kind: NotificationKind) -> u8 {
    match kind {
        NotificationKind::Info => 0,
        NotificationKind::Success => 1,
        NotificationKind::Warning => 2,
        NotificationKind::Error => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::notifications::Notification;
    use std::time::SystemTime;

    #[test]
    fn unread_counts_and_the_worst_kind() {
        let entry = |id, notification: Notification, read| Entry {
            id,
            at: SystemTime::UNIX_EPOCH,
            notification,
            read,
            expired: false,
        };
        let entries = vec![
            entry(0, Notification::error("Push failed"), true),
            entry(1, Notification::warning("Conflicts"), false),
            entry(2, Notification::success("Pushed"), false),
        ];
        assert_eq!(unread(&entries), 2);
        assert_eq!(unread_kind(&entries), Some(NotificationKind::Warning));
        assert_eq!(unread_kind(&entries[..1]), None);
    }
}
