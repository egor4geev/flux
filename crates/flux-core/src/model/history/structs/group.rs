use crate::model::history::Revision;

#[derive(Debug)]
pub(in crate::model::history) struct Group {
    /// A unique id of the document state after the group. Needed to tell whether the current state
    /// matches the saved one.
    pub(in crate::model::history) id: u64,
    pub(in crate::model::history) revisions: Vec<Revision>,
}
