use gpui::{Subscription, WeakEntity};

use crate::ClaudeStore;

pub(in crate::model::hub) struct FollowedStore {
    pub(in crate::model::hub) store: WeakEntity<ClaudeStore>,
    pub(in crate::model::hub) _subscriptions: [Subscription; 2],
}
