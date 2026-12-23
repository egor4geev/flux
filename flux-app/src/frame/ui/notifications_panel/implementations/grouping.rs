use std::cmp::Reverse;

use crate::base::notification_center::{NotificationGroup, NotificationId};

/// Puts notifications in the order of the window: by group, the group with the newest one first,
/// and the newest first in each.
pub(in crate::frame::ui::notifications_panel) fn sort_by_group<T>(
    rows: &mut [T],
    key: impl Fn(&T) -> (NotificationGroup, NotificationId),
) {
    let mut newest: Vec<(NotificationGroup, NotificationId)> = Vec::new();
    for row in rows.iter() {
        let (group, id) = key(row);
        match newest.iter_mut().find(|(known, _)| *known == group) {
            Some((_, latest)) => *latest = (*latest).max(id),
            None => newest.push((group, id)),
        }
    }
    rows.sort_by_key(|row| {
        let (group, id) = key(row);
        let latest = newest
            .iter()
            .find(|(known, _)| *known == group)
            .map(|(_, latest)| *latest);
        (Reverse(latest), Reverse(id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_with_the_latest_news_comes_first() {
        use NotificationGroup::{Files, Git};
        let mut rows = vec![(Git, 1), (Files, 2), (Git, 3), (Files, 4), (Git, 0)];
        sort_by_group(&mut rows, Clone::clone);
        assert_eq!(rows, [(Files, 4), (Files, 2), (Git, 3), (Git, 1), (Git, 0)]);
    }
}
