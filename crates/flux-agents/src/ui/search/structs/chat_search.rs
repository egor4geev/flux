use flux_agent::EntryId;
use gpui::{Entity, Subscription};

use flux_base::input::TextInput;

/// The search of one chat while its bar is open.
pub struct ChatSearch {
    pub(in crate::ui::search) query: Entity<TextInput>,
    /// The query of the last search, lowercased.
    pub(in crate::ui::search) needle: Vec<char>,
    /// The entries with matches, in the conversation's order, and how many each has.
    pub(in crate::ui::search) found: Vec<(EntryId, usize)>,
    pub(in crate::ui::search) total: usize,
    /// The current match, counted from the top of the conversation.
    pub(in crate::ui::search) current: Option<usize>,
    /// The conversation changed: search again before the next frame.
    pub(in crate::ui::search) stale: bool,
    pub(in crate::ui::search) _subscription: Subscription,
}
