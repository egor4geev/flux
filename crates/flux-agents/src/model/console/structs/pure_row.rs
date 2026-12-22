use crate::model::console::{ConsoleRowKind, RowKey};

/// A single row produced by pure windowless tree projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::model::console) struct PureRow {
    pub(in crate::model::console) key: RowKey,
    pub(in crate::model::console) kind: ConsoleRowKind,
    pub(in crate::model::console) node_index: Option<usize>,
}
