use std::collections::HashSet;

use flux_agent::SavedSession;
use flux_search::FuzzyMatch;
use gpui::Entity;

use crate::agents::ClaudeStore;

pub(in crate::agents::model::history) struct HistoryDelegate {
    pub(in crate::agents::model::history) store: Entity<ClaudeStore>,
    /// The sessions open in the window: marked.
    pub(in crate::agents::model::history) open: HashSet<String>,
    /// `None` while the transcripts are read.
    pub(in crate::agents::model::history) sessions: Option<Vec<SavedSession>>,
    pub(in crate::agents::model::history) matches: Vec<FuzzyMatch>,
    pub(in crate::agents::model::history) query: String,
    pub(in crate::agents::model::history) now: i64,
}
