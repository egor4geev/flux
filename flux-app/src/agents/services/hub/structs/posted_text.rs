use flux_agent::EntryId;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::services::hub) struct PostedText {
    pub(in crate::agents::services::hub) message: EntryId,
    pub(in crate::agents::services::hub) len: usize,
    pub(in crate::agents::services::hub) done: bool,
}
