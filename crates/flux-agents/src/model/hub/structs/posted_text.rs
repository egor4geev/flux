use flux_agent::EntryId;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::hub) struct PostedText {
    pub(in crate::model::hub) message: EntryId,
    pub(in crate::model::hub) len: usize,
    pub(in crate::model::hub) done: bool,
}
