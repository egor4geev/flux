use crate::git::model::branches::popup::{NodeKey, Section, TopAction};

/// What a row is, kept across rebuilds: the selection follows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git) enum RowId {
    Action(TopAction),
    Create,
    Node(NodeKey),
    Branch(usize, Section, String),
}
