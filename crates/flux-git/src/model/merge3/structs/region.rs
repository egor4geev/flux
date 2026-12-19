use std::ops::Range;

/// A changed region of a three-way merge, in units (lines or tokens) of each version, and which
/// sides changed it.
pub(in crate::model::merge3) struct Region {
    pub(in crate::model::merge3) base: Range<u32>,
    pub(in crate::model::merge3) ours: Range<u32>,
    pub(in crate::model::merge3) theirs: Range<u32>,
    pub(in crate::model::merge3) ours_changed: bool,
    pub(in crate::model::merge3) theirs_changed: bool,
}
