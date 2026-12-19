use crate::git::model::graph::{GraphRow, Lane};

/// The graph of a log: rows in the log's order.
#[derive(Debug, Clone, Default)]
pub struct GraphLayout {
    pub(in crate::git::model::graph) rows: Vec<GraphRow>,
    /// The lanes at the bottom edge of the last row.
    pub(in crate::git::model::graph) open: Vec<Lane>,
    /// The next new lane's color.
    pub(in crate::git::model::graph) next_color: u32,
}
