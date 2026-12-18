use gpui::{Subscription, WeakEntity};

use crate::agents::ClaudeStore;

pub(in crate::agents::services::hub) struct FollowedStore {
    pub(in crate::agents::services::hub) store: WeakEntity<ClaudeStore>,
    pub(in crate::agents::services::hub) _subscriptions: [Subscription; 2],
}
