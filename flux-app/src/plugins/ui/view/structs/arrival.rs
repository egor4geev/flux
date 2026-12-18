use std::time::Instant;

/// A row that came into a tree with a later view of the same screen: it unfolds; a card that came
/// from another column of a board slides in from that column's side, with a bounce. Kept by the
/// tree's state until it has settled: a `uniform_list` recycles its rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::plugins::ui::view) struct Arrival {
    /// When it starts: the rows that came together come one after another.
    pub(in crate::plugins::ui::view) since: Instant,
    /// Where it comes from: -1 the left, 1 the right; 0 — a new row, unfolding in place.
    pub(in crate::plugins::ui::view) side: f32,
}
