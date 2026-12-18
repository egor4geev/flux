use std::collections::HashMap;
use std::sync::Arc;

use gpui::EntityId;

use crate::base::notification_center::NotificationId;

/// The notifications of helpers being downloaded: by (the window's store, the plugin, the
/// helper).
#[derive(Default)]
pub(in crate::plugins::services::plugin_services) struct HelperDownloads(
    pub(in super::super) HashMap<(EntityId, Arc<str>, String), NotificationId>,
);
