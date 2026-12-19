use crate::model::selection::Range;
use crate::transaction::{Assoc, ChangeSet};

impl Range {
    pub fn new(anchor: usize, head: usize) -> Self {
        Self {
            anchor,
            head,
            goal_column: None,
        }
    }

    pub fn point(pos: usize) -> Self {
        Self::new(pos, pos)
    }

    pub fn from(&self) -> usize {
        self.anchor.min(self.head)
    }

    pub fn to(&self) -> usize {
        self.anchor.max(self.head)
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// Moves the cursor to `pos`. With `extend`, it extends the selection; otherwise it collapses
    /// it.
    pub fn put_cursor(&self, pos: usize, extend: bool) -> Self {
        Self::new(if extend { self.anchor } else { pos }, pos)
    }

    pub fn with_goal_column(mut self, column: Option<usize>) -> Self {
        self.goal_column = column;
        self
    }

    pub fn map(&self, changes: &ChangeSet) -> Self {
        Self::new(
            changes.map_pos(self.anchor, Assoc::After),
            changes.map_pos(self.head, Assoc::After),
        )
    }

    pub(in crate::model::selection) fn overlaps(&self, other: &Range) -> bool {
        self.from() < other.to() && other.from() < self.to()
            || self.from() == other.from()
            || self.to() == other.to()
    }

    pub(in crate::model::selection) fn merge(&self, other: &Range) -> Self {
        let from = self.from().min(other.from());
        let to = self.to().max(other.to());
        if self.anchor <= self.head {
            Self::new(from, to)
        } else {
            Self::new(to, from)
        }
    }
}
