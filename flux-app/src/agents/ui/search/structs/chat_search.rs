use flux_agent::EntryId;
use gpui::{Entity, Subscription};

use crate::base::input::TextInput;

/// The search of one chat while its bar is open.
pub struct ChatSearch {
    pub(in crate::agents::ui::search) query: Entity<TextInput>,
    /// The query of the last search, lowercased.
    pub(in crate::agents::ui::search) needle: Vec<char>,
    /// The entries with matches, in the conversation's order, and how many each has.
    pub(in crate::agents::ui::search) found: Vec<(EntryId, usize)>,
    pub(in crate::agents::ui::search) total: usize,
    /// The current match, counted from the top of the conversation.
    pub(in crate::agents::ui::search) current: Option<usize>,
    /// The conversation changed: search again before the next frame.
    pub(in crate::agents::ui::search) stale: bool,
    pub(in crate::agents::ui::search) _subscription: Subscription,
}
