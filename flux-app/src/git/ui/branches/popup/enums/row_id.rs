use crate::git::ui::branches::popup::{NodeKey, Section, TopAction};

/// What a row is, kept across rebuilds: the selection follows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git::ui::branches::popup) enum RowId {
    Action(TopAction),
    Create,
    Node(NodeKey),
    Branch(usize, Section, String),
}
