use gpui::{Context, actions};

use crate::base::notification_center::{NotificationCenter, NotificationGroup};
use crate::base::notifications::Notification;

actions!(notifications_panel, [FillDemo]);

pub fn fill(center: &mut NotificationCenter, cx: &mut Context<NotificationCenter>) {
    let samples = [
        Notification::success("Pushed 2 commits to origin/main").group(NotificationGroup::Git),
        Notification::info("rust-analyzer 2026-10-06 installed")
            .body("Language server for Rust, in ~/Library/Application Support/flux/servers")
            .group(NotificationGroup::LanguageServers),
        Notification::warning("Merge conflicts in 2 files")
            .body("Merging 'feature/x' into 'main' stopped on conflicts.")
            .action("Resolve…", crate::git::Refresh)
            .action("Abort Merge", crate::git::Refresh)
            .group(NotificationGroup::Git),
        Notification::info("src/main.rs changed on disk").group(NotificationGroup::Files),
        Notification::error("Push rejected")
            .body("Updates were rejected because the remote contains work that you do not have locally.")
            .action("Update Project…", crate::git::Refresh)
            .action("Details", crate::git::Refresh)
            .group(NotificationGroup::Git),
    ];
    for notification in samples {
        center.notify(notification, cx);
    }
    // The two oldest have been seen; the stale conflict notification lost its actions.
    let ids: Vec<_> = center.entries().iter().map(|entry| entry.id).collect();
    center.mark_read(ids[0], cx);
    center.mark_read(ids[1], cx);
    center.expire(ids[2], cx);
}
