use flux_agent::EntryId;
use flux_base::markdown::Needle;

/// What the transcript marks: the query and the current match (its entry and its number among the
/// entry's own matches).
#[derive(Debug, Clone, PartialEq)]
pub struct SearchMarks {
    pub needle: Needle,
    pub current: Option<(EntryId, usize)>,
}
