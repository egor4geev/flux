use crate::editor::model::scrollbar::{CHANGES, Column, MATCHES, PROBLEMS};

impl Column {
    /// Its left edge in the lane and its width.
    pub(in crate::editor::model::scrollbar) fn span(self) -> (f32, f32) {
        match self {
            Column::Changes => CHANGES,
            Column::Matches => MATCHES,
            Column::Problems => PROBLEMS,
        }
    }
}
