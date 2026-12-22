use crate::model::console::{AggregateStatus, PureRow};

/// Complete output of pure windowless tree projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::model::console) struct PureTree {
    pub(in crate::model::console) rows: Vec<PureRow>,
    pub(in crate::model::console) has_any_folders: bool,
    pub(in crate::model::console) total_active_count: usize,
    pub(in crate::model::console) now_aggregate: AggregateStatus,
    pub(in crate::model::console) root_recent_count: usize,
    pub(in crate::model::console) root_week_count: usize,
    pub(in crate::model::console) all_count: usize,
}
