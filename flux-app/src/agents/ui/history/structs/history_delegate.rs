use std::collections::HashSet;

use flux_agent::SavedSession;
use flux_search::FuzzyMatch;
use gpui::Entity;

use crate::agents::ClaudeStore;

pub(in crate::agents::ui::history) struct HistoryDelegate {
    pub(in crate::agents::ui::history) store: Entity<ClaudeStore>,
    /// The sessions open in the window: marked.
    pub(in crate::agents::ui::history) open: HashSet<String>,
    /// `None` while the transcripts are read.
    pub(in crate::agents::ui::history) sessions: Option<Vec<SavedSession>>,
    pub(in crate::agents::ui::history) matches: Vec<FuzzyMatch>,
    pub(in crate::agents::ui::history) query: String,
    pub(in crate::agents::ui::history) now: i64,
}
