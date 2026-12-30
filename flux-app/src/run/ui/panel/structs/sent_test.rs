use std::time::Instant;

use flux_run::TestId;
use gpui::{EntityId, Subscription};

/// A failed test that went to a chat; until its next run the way to the chat stands in place of
/// the button.
pub(in crate::run::ui::panel) struct SentTest {
    pub(in crate::run::ui::panel) tab: u64,
    pub(in crate::run::ui::panel) test: TestId,
    pub(in crate::run::ui::panel) run: Option<Instant>,
    /// The session of the chat.
    pub(in crate::run::ui::panel) chat: EntityId,
    /// The chat may give the message back.
    pub(in crate::run::ui::panel) _returned: Subscription,
}
