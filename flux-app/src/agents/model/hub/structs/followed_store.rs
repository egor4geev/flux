use gpui::{Subscription, WeakEntity};

use crate::agents::ClaudeStore;

pub(in crate::agents::model::hub) struct FollowedStore {
    pub(in crate::agents::model::hub) store: WeakEntity<ClaudeStore>,
    pub(in crate::agents::model::hub) _subscriptions: [Subscription; 2],
}
