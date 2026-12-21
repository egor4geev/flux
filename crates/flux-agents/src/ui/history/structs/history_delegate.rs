use std::collections::HashSet;

use flux_agent::SavedSession;
use flux_search::FuzzyMatch;
use gpui::Entity;

use crate::ClaudeStore;

pub struct HistoryDelegate {
    pub(in crate::ui::history) store: Entity<ClaudeStore>,
    /// The sessions open in the window: marked.
    pub(in crate::ui::history) open: HashSet<String>,
    /// `None` while the transcripts are read.
    pub(in crate::ui::history) sessions: Option<Vec<SavedSession>>,
    pub(in crate::ui::history) matches: Vec<FuzzyMatch>,
    pub(in crate::ui::history) query: String,
    pub(in crate::ui::history) now: i64,
}
