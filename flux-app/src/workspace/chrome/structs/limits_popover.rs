use gpui::{Entity, FocusHandle, Subscription};

use crate::agents::AgentStore;

/// The limits of the subscriptions, over the status bar's item: every agent that has them, both
/// windows, when each starts anew.
pub(in crate::workspace) struct LimitsPopover {
    pub(in crate::workspace::chrome) store: Entity<AgentStore>,
    pub(in crate::workspace::chrome) focus_handle: FocusHandle,
    pub(in crate::workspace::chrome) _subscription: Subscription,
}
