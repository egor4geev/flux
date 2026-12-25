use flux_agent::EntryId;
use gpui::{Entity, Subscription};

use crate::ui::search::SearchTexts;
use flux_base::input::TextInput;
use flux_base::markdown::Needle;

/// The search of one chat while its bar is open.
pub struct ChatSearch {
    pub(in crate::ui::search) query: Entity<TextInput>,
    /// ⌥⌘C: the case of the query matters.
    pub(in crate::ui::search) case_sensitive: bool,
    /// What the last search looked for.
    pub(in crate::ui::search) needle: Needle,
    pub(in crate::ui::search) texts: SearchTexts,
    /// The entries with matches, in the conversation's order, and how many each has.
    pub(in crate::ui::search) found: Vec<(EntryId, usize)>,
    pub(in crate::ui::search) total: usize,
    /// The current match, counted from the top of the conversation.
    pub(in crate::ui::search) current: Option<usize>,
    /// The conversation changed: search again before the next frame.
    pub(in crate::ui::search) stale: bool,
    pub(in crate::ui::search) _subscription: Subscription,
}
