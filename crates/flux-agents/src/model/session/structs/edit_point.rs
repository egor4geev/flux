use flux_agent::EntryId;

/// Where an edited message goes back to: the conversation from `from` onward is dropped, and the
/// backend continues at `resume_at` (the message's parent) or starts fresh when `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct EditPoint {
    pub from: EntryId,
    pub resume_at: Option<String>,
}
