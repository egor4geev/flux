use flux_agent::EntryId;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::model::hub) struct PostedText {
    pub(in crate::agents::model::hub) message: EntryId,
    pub(in crate::agents::model::hub) len: usize,
    pub(in crate::agents::model::hub) done: bool,
}
