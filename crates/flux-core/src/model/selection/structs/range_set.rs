use crate::model::selection::Range;

/// A set of selections (multi-cursor). Always non-empty, sorted, and non-overlapping. `primary` is
/// the main selection, which scrolling follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub(in crate::model::selection) ranges: Vec<Range>,
    pub(in crate::model::selection) primary: usize,
}
