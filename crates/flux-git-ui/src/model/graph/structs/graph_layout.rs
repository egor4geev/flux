use crate::model::graph::GraphRow;

/// The graph of a log: rows in the log's order.
#[derive(Debug, Clone, Default)]
pub struct GraphLayout {
    pub(in crate::model::graph) rows: Vec<GraphRow>,
    /// The lanes at the bottom edge of the last row: the commit each waits for, `None` — a free one between others.
    pub(in crate::model::graph) open: Vec<Option<String>>,
    /// The most lanes a row has.
    pub(in crate::model::graph) width: usize,
}
