use crate::{Board, Placement};

/// Chat-local state. The workspace owns the one live renderer shared by all tabs.
#[derive(Debug, Default)]
pub struct Deck {
    pub(in crate::model) boards: Vec<Board>,
    pub(in crate::model) current: Option<usize>,
    pub(in crate::model) placement: Placement,
    pub(in crate::model) selected_by_user: bool,
    pub(in crate::model) has_news: bool,
    pub(in crate::model) revision: u64,
}
