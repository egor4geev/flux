/// A lane open between rows: the commit it waits for and its color.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::git::model::graph) struct Lane {
    pub(in crate::git::model::graph) oid: String,
    pub(in crate::git::model::graph) color: u32,
}
