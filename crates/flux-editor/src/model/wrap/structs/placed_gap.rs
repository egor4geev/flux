/// Where a gap is among a view's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::model::wrap) struct PlacedGap {
    /// The first of its empty rows (or where they would be).
    pub(in crate::model::wrap) row: usize,
    /// How far the rows of the text after it are moved, down or up.
    pub(in crate::model::wrap) shift: isize,
}
