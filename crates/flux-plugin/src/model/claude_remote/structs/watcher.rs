use std::sync::Arc;

use crate::runtime::EventSender;

/// A watching instance's queue; the token tells it from another instance of the same plugin.
pub(in crate::model::claude_remote) struct Watcher {
    pub(in crate::model::claude_remote) token: u64,
    pub(in crate::model::claude_remote) plugin: Arc<str>,
    pub(in crate::model::claude_remote) events: EventSender,
}
