use crate::model::history::Group;

#[derive(Debug, Default)]
pub struct History {
    pub(in crate::model::history) undo: Vec<Group>,
    pub(in crate::model::history) redo: Vec<Group>,
    pub(in crate::model::history) next_id: u64,
}
