use std::collections::HashSet;

use flux_agent::SavedSession;
use gpui::{Entity, Subscription, UniformListScrollHandle};

use crate::AgentStore;
use crate::model::history::HistoryRow;
use flux_base::input::TextInput;

/// "Sessions": every session of the project by its day, with a filter and the archive.
pub struct SessionsPopup {
    pub(in crate::ui::history) store: Entity<AgentStore>,
    /// The sessions open in the window: marked.
    pub(in crate::ui::history) open: HashSet<String>,
    /// The ones the console knows at once, then read anew; `None` — nothing read yet.
    pub(in crate::ui::history) sessions: Option<Vec<SavedSession>>,
    pub(in crate::ui::history) rows: Vec<HistoryRow>,
    pub(in crate::ui::history) filter: Entity<TextInput>,
    pub(in crate::ui::history) selected: usize,
    pub(in crate::ui::history) show_archived: bool,
    pub(in crate::ui::history) scroll: UniformListScrollHandle,
    pub(in crate::ui::history) now: i64,
    pub(in crate::ui::history) _subscription: Subscription,
}
