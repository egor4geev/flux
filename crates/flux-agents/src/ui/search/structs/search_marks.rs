use flux_agent::EntryId;

/// What the transcript marks: the query and the current match (its entry and its number among the
/// entry's own matches).
#[derive(Debug, Clone, PartialEq)]
pub struct SearchMarks {
    pub needle: Vec<char>,
    pub current: Option<(EntryId, usize)>,
}
