//! Notification for an agent blocked by its country check.

use crate::i18n::{tr, trf};
use crate::model::region_guard::{CheckCountry, Refusal};
use crate::notification_center::NotificationGroup;
use crate::notifications::Notification;

/// "{agent_name} is blocked" notification with the reason and "Check Again".
pub fn notification_for(agent_name: &str, refusal: &Refusal) -> Notification {
    Notification::error(trf("{0} is blocked", &[&agent_name]))
        .body(refusal.reason())
        .action(tr("Check Again"), CheckCountry)
        .group(NotificationGroup::Claude)
}
