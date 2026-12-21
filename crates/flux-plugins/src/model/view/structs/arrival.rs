use std::time::Instant;

/// A row that came into a tree with a later view of the same screen: it unfolds; a card that came
/// from another column of a board slides in from that column's side, with a bounce. Kept by the
/// tree's state until it has settled: a `uniform_list` recycles its rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Arrival {
    /// When it starts: the rows that came together come one after another.
    pub(crate) since: Instant,
    /// Where it comes from: -1 the left, 1 the right; 0 — a new row, unfolding in place.
    pub(crate) side: f32,
}
