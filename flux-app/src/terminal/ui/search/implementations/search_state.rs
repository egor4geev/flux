use flux_term::{SearchMatch, SearchOptions};

use crate::terminal::ui::search::{SearchState, Status};

impl SearchState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub(in crate::terminal::ui::search) fn options(&self) -> SearchOptions {
        SearchOptions {
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
            regex: self.regex,
        }
    }

    pub(in crate::terminal::ui::search) fn active_match(&self) -> Option<SearchMatch> {
        self.matches.get(self.active?).copied()
    }

    pub(in crate::terminal::ui::search) fn clear_results(&mut self) {
        self.status = Status::Idle;
        self.matches.clear();
        self.active = None;
    }
}
