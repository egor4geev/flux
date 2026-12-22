//! Where a position goes when text is inserted at it.

/// Which side of an insertion a position sticks to when the insertion is exactly at that position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assoc {
    Before,
    After,
}
