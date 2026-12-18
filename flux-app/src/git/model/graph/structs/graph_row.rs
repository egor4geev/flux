use crate::git::model::graph::Segment;

/// One row of the graph: the commit's node and the lines that pass through the row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GraphRow {
    /// The lane of the commit's node.
    pub lane: usize,
    /// How many lanes the row occupies (its width in lanes).
    pub lanes: usize,
    /// The node's color.
    pub color: u32,
    /// From the top edge (lane `from`) to the node's level (lane `to`).
    pub top: Vec<Segment>,
    /// From the node's level (lane `from`) to the bottom edge (lane `to`).
    pub bottom: Vec<Segment>,
}
