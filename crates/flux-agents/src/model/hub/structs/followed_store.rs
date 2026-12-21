use gpui::{Subscription, WeakEntity};

use crate::AgentStore;

pub(in crate::model::hub) struct FollowedStore {
    pub(in crate::model::hub) store: WeakEntity<AgentStore>,
    pub(in crate::model::hub) _subscriptions: [Subscription; 2],
}
