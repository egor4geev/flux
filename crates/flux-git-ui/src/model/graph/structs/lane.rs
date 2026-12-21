/// A lane open between rows: the commit it waits for and its color.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::graph) struct Lane {
    pub(in crate::model::graph) oid: String,
    pub(in crate::model::graph) color: u32,
}
