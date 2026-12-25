use crate::model::console::{AggregateStatus, PureRow};

/// Complete output of pure windowless tree projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::model::console) struct PureTree {
    pub(in crate::model::console) rows: Vec<PureRow>,
    pub(in crate::model::console) has_any_folders: bool,
    /// The active sessions in no folder.
    pub(in crate::model::console) now_count: usize,
    pub(in crate::model::console) now_aggregate: AggregateStatus,
}
