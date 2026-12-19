use flux_core::Rope;

/// A text prepared for many conversions: the rope-only line breaks are found once. The free
/// functions above build one per call; convert batches (diagnostics, edits) through one `Lines`.
pub struct Lines<'a> {
    pub(in crate::model::position) text: &'a Rope,
    /// Character indices of the line breaks that only the rope counts, ascending.
    pub(in crate::model::position) extra: Vec<usize>,
}
